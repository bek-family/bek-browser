//! A tab whose page is a Bek app: a WebAssembly component fetched (a file
//! or a URL) and compiled on a thread of its own, started by bek-sdk's
//! apphost as the phone starts it, its page drawn by Bek's engine in a
//! column as wide as the phone's page, in the middle of the tab. Until it
//! runs, the tab says it is opening it, or why it could not.

mod desk;
mod input;
mod load;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use apphost::{App, Manifest, StoreAsk, StoreShown, StoreView};
pub use apphost::{AudioAsk, AudioView, MAX_PICKED, PickAsk, Picked, VideoAsk, copy_into};
use page::{Change, Viewport};
use render::{Bitmap, Canvas, Color, Fonts, Rect};

pub(crate) use self::desk::{NETWORK, home, write_whole, xdg};
pub use self::desk::{cache_folder, data_folder, keep_files_in, locale, shared_file, speak};
pub use self::input::{AppInput, FIELD_MENU, FieldKind};
use self::load::Loaded;
pub use self::load::engine;
use crate::language::Language;
use crate::view::View;
pub use page::Ability;

/// How wide an app's page is: the phone's page (536 pixels, the screen of
/// the phone in QEMU without its bars), whatever the window's width.
pub const COLUMN: f32 = 536.0;
/// What is around the column, in each theme: Bek UI's ground.
const LIGHT_GROUND: Color = Color::rgb(0xF2_F3_F7);
const DARK_GROUND: Color = Color::rgb(0x0E_0E_12);

/// What a tab says when the app its address names is not installed.
pub(crate) const NOT_INSTALLED: &str = "{name} is not installed";

/// What the store's window shows until its page comes, how long the line
/// on it takes to cross it, and how often it moves.
const OPENING: &str = include_str!("../ui/opening.html");
const OPENING_STYLE: &str = include_str!("../ui/opening.css");
const CROSSING: f32 = 1.1;
const STEP: Duration = Duration::from_millis(33);

const STATUS: &str = include_str!("../ui/app-status.html");
const STATUS_STYLE: &str = include_str!("../ui/app-status.css");

/// What wakes the platform's window from another thread: an app's
/// component has come, an app's fetch has its answer.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// Where an app is in its life.
enum State {
    /// Its component being fetched and compiled.
    Loading(Receiver<Result<Loaded, String>>),
    Running(Box<App>),
    Failed(String),
    /// Its address answered with a web page: the tab shows it instead.
    Page,
}

/// An app's tab.
pub struct AppTab {
    uri: String,
    state: State,
    /// Its name and its title, once its manifest is read.
    name: Option<String>,
    title: Option<String>,
    /// What a finger, or a held button, is doing to the page; the page it
    /// flicked, moving on.
    drag: page::Drag,
    flick: page::Flick,
    /// What its page drew last, to draw only what changes.
    drawn: page::Drawn,
    pressed: Option<input::Press>,
    /// The text field in focus: its caret, what is selected in it; what a
    /// person copied or cut from it, for the clipboard; when its caret
    /// next blinks.
    editor: page::Editor,
    field_copied: Option<String>,
    blink_at: Option<Instant>,
    viewport: Viewport,
    /// How many of the canvas's pixels a pixel of the window's is.
    device: f32,
    dark: bool,
    redraw: bool,
    waker: Waker,
    /// What the person lets it do, for an app installed from the store.
    allowed: Option<Vec<String>>,
    /// Where its data is kept in place of the browser's data folder: a
    /// private window's, gone with it.
    data: Option<PathBuf>,
    /// What it was last told plays.
    heard: AudioView,
    /// A part of the program itself (the Store app), which takes the whole
    /// width and speaks the language the settings say.
    own: Option<Own>,
}

/// An app the program carries in itself.
#[derive(Clone, Copy)]
struct Own {
    component: &'static [u8],
    language: Language,
    since: Instant,
}

/// A private window's apps' data: a folder of its own, removed when the
/// window closes.
#[derive(Debug)]
pub struct Scratch(PathBuf);

/// What a scratch folder's name starts with; the browser's process number
/// and the folder's follow.
const SCRATCH: &str = "bek-browser-private-";

impl Scratch {
    /// A folder no other window has, made when an app first keeps
    /// something in it. Those a browser left behind, ended before it could
    /// remove them, are removed first.
    #[must_use]
    pub fn new() -> Self {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let folder = std::env::temp_dir();
        sweep(&folder);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        Self(folder.join(format!("{SCRATCH}{}-{number}", std::process::id())))
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.0
    }
}

impl Default for Scratch {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The scratch folders in `folder` of browsers no longer running removed.
fn sweep(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(process) = name.to_str().and_then(|name| name.strip_prefix(SCRATCH)) else {
            continue;
        };
        let process = process.split('-').next().unwrap_or_default();
        if process.parse::<u32>().is_ok() && !Path::new("/proc").join(process).exists() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

impl AppTab {
    /// The app at `uri`, fetched and compiled on a thread that wakes
    /// `waker` when it is done.
    #[must_use]
    pub fn open(uri: &str, waker: Waker) -> Self {
        Self::allowed(uri, None, waker)
    }

    /// The app installed at `uri`, let do only what `allowed` says, if
    /// anything is said.
    #[must_use]
    pub fn allowed(uri: &str, allowed: Option<Vec<String>>, waker: Waker) -> Self {
        let coming = load::spawn(uri.to_owned(), Arc::clone(&waker));
        Self::open_with(uri, coming, allowed, waker)
    }

    fn open_with(
        uri: &str,
        coming: Receiver<Result<Loaded, String>>,
        allowed: Option<Vec<String>>,
        waker: Waker,
    ) -> Self {
        let state = State::Loading(coming);
        let viewport = Viewport::new(Rect::new(0.0, 0.0, 0.0, 0.0), false);
        Self {
            uri: uri.to_owned(),
            state,
            name: None,
            title: None,
            drag: page::Drag::default(),
            flick: page::Flick::default(),
            drawn: page::Drawn::default(),
            pressed: None,
            editor: page::Editor::new(Instant::now()),
            field_copied: None,
            blink_at: None,
            viewport,
            device: 1.0,
            dark: false,
            redraw: true,
            waker,
            allowed,
            data: None,
            heard: AudioView::default(),
            own: None,
        }
    }

    /// The tab, its app's data kept under `folder` (a private window's
    /// [`Scratch`]) instead of the browser's data folder.
    #[must_use]
    pub fn kept_in(mut self, folder: Option<&Path>) -> Self {
        self.data = folder.map(Path::to_path_buf);
        self
    }

    /// The app `component`, which the program carries in itself, its page
    /// as wide as the window, speaking `language`.
    #[must_use]
    pub fn carried(component: &'static [u8], language: Language, waker: Waker) -> Self {
        let coming = load::carried(component, Arc::clone(&waker));
        let own = Some(Own { component, language, since: Instant::now() });
        Self { own, ..Self::open_with("bek:store", coming, None, waker) }
    }

    /// The store as it is now, for the Store app to show: whether it runs
    /// yet to be shown it.
    pub fn set_store(&mut self, view: StoreView) -> bool {
        let State::Running(app) = &mut self.state else {
            return false;
        };
        app.set_store(view);
        app.refresh();
        true
    }

    /// What the Store app asked of the store since it was last asked.
    pub fn take_store_asks(&mut self) -> Vec<StoreAsk> {
        match &mut self.state {
            State::Running(app) => app.take_store_asks(),
            _ => Vec::new(),
        }
    }

    /// A picture of the repository's the Store app asked for; none when it
    /// did not come.
    pub fn give_store_picture(&mut self, asked: &StoreShown, picture: Option<Bitmap>) {
        if let State::Running(app) = &mut self.state {
            app.give_store_picture(asked, picture);
        }
    }

    /// The repository's pictures that did not come asked for again.
    pub fn retry_store_pictures(&mut self) {
        if let State::Running(app) = &mut self.state {
            app.retry_store_pictures();
        }
    }

    /// A tab that cannot show the app at `uri`, saying `why`.
    #[must_use]
    pub fn failed(uri: &str, why: &str, waker: Waker) -> Self {
        let (sender, coming) = std::sync::mpsc::channel();
        let _ = sender.send(Err(why.to_owned()));
        let mut app = Self::open_with(uri, coming, None, waker);
        app.poll();
        app
    }

    /// The app started once its component has come: whether it changed.
    pub fn poll(&mut self) -> bool {
        let State::Loading(coming) = &self.state else {
            return false;
        };
        let component = match coming.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("the app's loader stopped".to_owned()),
            Ok(component) => component,
        };
        self.state = match component {
            Ok(Loaded::Page) => State::Page,
            Ok(Loaded::Component(bytes)) => match self.start(&bytes) {
                Ok(app) => State::Running(Box::new(app)),
                Err(error) => State::Failed(error),
            },
            Err(error) => State::Failed(error),
        };
        self.update();
        self.redraw = true;
        true
    }

    /// The app updated if it has something to answer (a frame it asked
    /// for, a fetch answered): whether its page changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        if !matches!(self.state, State::Running(_)) {
            // The line of the window opening moves.
            self.redraw |= self.own.is_some();
            return false;
        }
        // The caret blinks: drawn again, and woken for its next blink — a
        // time to come, so the window is not woken over and over at once.
        if self.blink_at.is_some_and(|blink| now >= blink) {
            self.blink_at = self.editor.next_blink(now);
            self.redraw = true;
        }
        self.fling(now);
        let State::Running(app) = &self.state else {
            return false;
        };
        if !app.wants_update(now) {
            return false;
        }
        self.update();
        true
    }

    /// When the app wants its next frame, if it does.
    #[must_use]
    pub fn next_frame(&self) -> Option<Instant> {
        match &self.state {
            State::Running(app) => {
                let flick = self.flick.next_frame();
                app.next_frame().into_iter().chain(self.blink_at).chain(flick).min()
            }
            State::Loading(_) if self.own.is_some() => Some(Instant::now() + STEP),
            _ => None,
        }
    }

    /// The tab's page kept by the platform as it is drawn, in the screen's
    /// own memory: what moves on it is moved there, as each
    /// [`AppTab::draw`] says.
    pub fn keep_elsewhere(&mut self) {
        self.drawn = page::Drawn::kept_elsewhere();
    }

    /// The tab drawn over the whole of `canvas`, `device` of its pixels a
    /// pixel of the window's and the page `zoom` percent large: the app's
    /// page in its column, or what the tab says until it runs, in
    /// `language`.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        fonts: &mut Fonts,
        (dark, language): (bool, Language),
        (device, zoom): (f32, u16),
    ) -> Change {
        if dark != self.dark {
            self.dark = dark;
            self.theme_changed();
        }
        self.device = device;
        let ground = if dark { DARK_GROUND } else { LIGHT_GROUND };
        let scale = device * f32::from(zoom) / 100.0;
        let (width, height) = (canvas.width() as f32, canvas.height() as f32);
        let column = if self.own.is_some() { width } else { (COLUMN * scale).min(width) };
        let rect = Rect::new(((width - column) / 2.0).floor(), 0.0, column, height);
        self.viewport = Viewport { scale, ..Viewport::new(rect, dark) };
        match &mut self.state {
            State::Running(app) => {
                if self.own.is_some() {
                    app.set_store_density(scale);
                }
                let (document, images) = app.page();
                let now = Instant::now();
                let parts = (canvas, fonts, images);
                let editor = Some((&mut self.editor, now));
                let change = self.drawn.draw(document, self.viewport, parts, editor, ground);
                self.blink_at = self.editor.next_blink(now);
                return change;
            }
            State::Loading(_) if let Some(own) = self.own => {
                draw_opening(canvas, fonts, (dark, scale), own.since.elapsed());
            }
            State::Loading(_) | State::Page => {
                canvas.clear(ground);
                draw_status(canvas, fonts, (dark, device, language), None);
            }
            State::Failed(why) => {
                canvas.clear(ground);
                draw_status(canvas, fonts, (dark, device, language), Some(why));
            }
        }
        Change::whole(canvas)
    }

    /// The page a finger flicked moved on to `now`, stopped at its end.
    fn fling(&mut self, now: Instant) {
        let State::Running(app) = &mut self.state else {
            return;
        };
        let Some((by, at)) = self.flick.step(now, self.viewport.scale) else {
            return;
        };
        if page::scroll_at(app.page().0, self.viewport, at, (-by.0, -by.1)) {
            self.redraw = true;
        } else {
            self.flick.stop();
        }
    }

    /// The page drawn again: its zoom, or the size of its text, changed.
    pub fn touch(&mut self) {
        self.redraw = true;
    }

    /// Whether the page changed since it was last asked.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    /// Whether what it shows is the app's own, or why it cannot be shown,
    /// and no longer that it is opening.
    #[must_use]
    pub fn is_open(&self) -> bool {
        !matches!(self.state, State::Loading(_))
    }

    /// The app's title, once its manifest is read.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The app's own name (`notes`), once its manifest is read.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Why the app could not be opened, when it could not.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        match &self.state {
            State::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// Whether its address turned out to be a web page's, not an app's:
    /// its tab shows the page instead.
    #[must_use]
    pub fn is_page(&self) -> bool {
        matches!(self.state, State::Page)
    }

    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The app started again from its component, its store kept.
    #[must_use]
    pub fn reloaded(&self) -> Self {
        if let Some(own) = self.own {
            return Self::carried(own.component, own.language, Arc::clone(&self.waker));
        }
        Self::allowed(&self.uri, self.allowed.clone(), Arc::clone(&self.waker))
            .kept_in(self.data.as_deref())
    }

    /// Whether the page takes Back now: it listens for it, as an app does
    /// while it has somewhere of its own to go back to.
    pub fn takes_back(&mut self) -> bool {
        let State::Running(app) = &mut self.state else {
            return false;
        };
        let root = app.page().0.node(page::dom::ROOT).and_then(page::dom::Node::element);
        root.is_some_and(|root| root.listeners.iter().any(|kind| kind == "back"))
    }

    /// The page's Back: whether it took it.
    pub fn back(&mut self) -> bool {
        let State::Running(app) = &mut self.state else {
            return false;
        };
        let taken = page::back(app.page().0);
        if taken {
            self.update();
        }
        taken
    }

    /// The file picker the app asked for (`pick`), for the platform's
    /// window to show the desktop's.
    pub fn take_pick_asks(&mut self) -> Vec<PickAsk> {
        match &mut self.state {
            State::Running(app) => app.take_pick_asks(),
            _ => Vec::new(),
        }
    }

    /// What became of the app's picker `id`, which it reads at its next
    /// update.
    pub fn answer_pick(&mut self, id: u32, picked: Picked) {
        if let State::Running(app) = &mut self.state {
            app.answer_pick(id, picked);
        }
    }

    /// What the app copied since it was last asked, for the platform's
    /// window to put on the clipboard: its text, and whether it is secret.
    pub fn take_copied(&mut self) -> Option<(String, bool)> {
        if let Some(text) = self.field_copied.take() {
            return Some((text, false));
        }
        match &mut self.state {
            State::Running(app) => app.take_copied().map(|copied| (copied.text, copied.secret)),
            _ => None,
        }
    }

    /// What the app asked of the sound, and of its video, since it was
    /// last asked: for the platform's window to play.
    pub fn take_media_asks(&mut self) -> (Vec<AudioAsk>, Vec<VideoAsk>) {
        match &mut self.state {
            State::Running(app) => (app.take_audio_asks(), app.take_video_asks()),
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// What plays now, for the app's `audio` to read; an update asked for
    /// when a song began, paused, went on or ended, for it to follow.
    pub fn set_audio(&mut self, view: AudioView) {
        let State::Running(app) = &mut self.state else {
            return;
        };
        let changed = (&view.playing, view.paused) != (&self.heard.playing, self.heard.paused);
        app.set_audio(view.clone());
        self.heard = view;
        if changed {
            app.refresh();
        }
    }

    /// A frame of the app's video, `width` by `height`, straight RGBA.
    pub fn put_video_frame(&mut self, width: u32, height: u32, rgba: Vec<u8>) {
        if let State::Running(app) = &mut self.state
            && app.put_video_frame(width, height, rgba)
        {
            self.redraw = true;
        }
    }

    /// The app's video ended, or could not play: its last frame stays.
    pub fn video_ended(&mut self) {
        if let State::Running(app) = &mut self.state {
            app.video_ended();
            app.refresh();
        }
    }

    /// An address the app asked to open (`open-app`).
    pub fn take_open_request(&mut self) -> Option<String> {
        match &mut self.state {
            State::Running(app) => app.take_open_request(),
            _ => None,
        }
    }

    fn start(&mut self, bytes: &[u8]) -> Result<App, String> {
        let manifest = Manifest::of_component(bytes).ok();
        let (locale, language) = self.locale();
        self.title = manifest.as_ref().map(|manifest| manifest.title(&language).to_owned());
        self.name = manifest.as_ref().map(|manifest| manifest.name.clone());
        let waker = Arc::clone(&self.waker);
        let mut setup =
            desk::setup(manifest.as_ref(), self.allowed.as_deref(), (&locale, self.dark), waker);
        if let Some(folder) = &self.data {
            let own = setup.data.strip_prefix(data_folder()).map(Path::to_path_buf);
            setup.data = folder.join(own.unwrap_or_else(|_| PathBuf::from("apps")));
        }
        let engine = engine()?;
        App::start(&engine, bytes, setup).map_err(|error| error.to_string())
    }

    /// The language and region the app is told, and its language: the
    /// desktop's, or, for one the program carries, the settings'.
    fn locale(&self) -> (String, String) {
        match self.own {
            Some(own) => (own.language.code().to_owned(), own.language.code().to_owned()),
            None => locale(),
        }
    }

    /// The app updated: what it logged said, what it asked done; a trap
    /// stops it, saying why.
    fn update(&mut self) {
        let State::Running(app) = &mut self.state else {
            return;
        };
        let result = app.update();
        for line in app.take_logs() {
            eprintln!("bek-browser: {}: {line}", self.uri);
        }
        self.redraw = true;
        if let Err(error) = result {
            self.state = State::Failed(error.to_string());
        }
    }

    /// The app told of the desktop's new theme.
    fn theme_changed(&mut self) {
        if let State::Running(app) = &mut self.state {
            let language =
                self.own.map_or_else(|| locale().1, |own| own.language.code().to_owned());
            app.set_system(desk::system(self.dark, &language));
            app.refresh();
            self.update();
        }
    }
}

/// The store's window until its page comes, `waited` so far.
fn draw_opening(
    canvas: &mut Canvas,
    fonts: &mut Fonts,
    (dark, scale): (bool, f32),
    waited: Duration,
) {
    let Ok(mut view) = View::new(OPENING, OPENING_STYLE, Language::English) else {
        return;
    };
    // From before the line's start to past its end, again and again.
    let part = (waited.as_secs_f32() / CROSSING).fract() * 140.0 - 40.0;
    let moved = format!("left: {part:.1}%");
    let placed = view.find("part").map(|line| view.document.set_attribute(line, "style", &moved));
    if placed.is_ok() {
        view.draw(canvas, fonts, dark, scale);
    }
}

/// What a tab says until its app runs: that it is opening, or why it
/// could not be opened.
fn draw_status(
    canvas: &mut Canvas,
    fonts: &mut Fonts,
    (dark, scale, language): (bool, f32, Language),
    failure: Option<&str>,
) {
    let Ok(mut view) = View::new(STATUS, STATUS_STYLE, language) else {
        return;
    };
    let words = if failure.is_some() { "word-failed" } else { "word-loading" };
    let shown = (|| -> Result<(), crate::view::Error> {
        let title = view.words(words)?;
        let (title_node, detail) = (view.find("title")?, view.find("detail")?);
        view.write(title_node, &title)?;
        view.write(detail, failure.unwrap_or_default())?;
        Ok(())
    })();
    if shown.is_ok() {
        let mut page = Canvas::new(canvas.width(), canvas.height());
        view.draw(&mut page, fonts, dark, scale);
        canvas.copy_from(&page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fields_kind_is_its_inputmode_else_its_type_and_a_password_always_one() {
        assert_eq!(FieldKind::of("textarea", Some("password"), None), FieldKind::Lines);
        assert_eq!(FieldKind::of("input", Some("Password "), Some("numeric")), FieldKind::Password);
        assert_eq!(FieldKind::of("input", Some("text"), Some("tel")), FieldKind::Phone);
        assert_eq!(FieldKind::of("input", Some("number"), None), FieldKind::Number);
        assert_eq!(FieldKind::of("input", Some("search"), Some("email")), FieldKind::Email);
        assert_eq!(FieldKind::of("input", Some("url"), None), FieldKind::Address);
        assert_eq!(FieldKind::of("input", None, None), FieldKind::Text);
        assert_eq!(FieldKind::of("input", Some("color"), Some("")), FieldKind::Text);
    }

    #[test]
    fn a_private_windows_app_keeps_its_data_in_a_folder_gone_with_the_window() {
        let scratch = Scratch::new();
        let folder = scratch.folder().to_path_buf();
        std::fs::create_dir_all(folder.join("apps/counter")).unwrap();
        let app = AppTab::failed("bek://counter", "gone", Arc::new(|| {}));
        let app = app.kept_in(Some(&folder));
        assert_eq!(app.reloaded().data.as_deref(), Some(folder.as_path()), "kept there again");
        assert_ne!(Scratch::new().folder(), folder, "each window its own");
        drop(scratch);
        assert!(!folder.exists());
    }

    #[test]
    fn a_scratch_folder_a_browser_left_behind_is_removed_once_it_has_ended() {
        let folder = std::env::temp_dir().join(format!("bek-sweep-{}", std::process::id()));
        // No process has the largest number a process may have.
        let (left, living) =
            (folder.join(format!("{SCRATCH}4194304-0")), folder.join(format!("{SCRATCH}1-0")));
        std::fs::create_dir_all(left.join("apps")).unwrap();
        std::fs::create_dir_all(&living).unwrap();
        sweep(&folder);
        assert!(!left.exists() && living.exists(), "process 1 is running");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The counter, from `tests/apps`, running.
    fn counter() -> AppTab {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/counter.wasm");
        let mut app = AppTab::open(&format!("file://{path}"), Arc::new(|| {}));
        let started = Instant::now();
        while !app.poll() {
            assert!(started.elapsed() < Duration::from_secs(120), "the counter did not come");
            std::thread::sleep(Duration::from_millis(20));
        }
        app
    }

    fn page_text(app: &mut AppTab) -> String {
        match &mut app.state {
            State::Running(app) => app.page().0.outline().join("\n"),
            State::Failed(why) => panic!("the app failed: {why}"),
            State::Loading(_) | State::Page => String::new(),
        }
    }

    #[test]
    fn an_app_opens_in_a_column_and_a_click_is_a_tap() {
        let (mut app, mut fonts) = (counter(), Fonts::new());
        assert_eq!(app.title(), Some("Counter"));
        let mut canvas = Canvas::new(900, 700);
        app.draw(&mut canvas, &mut fonts, (false, Language::English), (1.0, 100));
        assert_eq!(app.viewport.rect, Rect::new(182.0, 0.0, COLUMN, 700.0), "in the middle");
        assert!(page_text(&mut app).contains("\"0\""));
        let State::Running(running) = &mut app.state else { unreachable!() };
        let (_, at) = page::buttons(running.page().0, app.viewport).pop().expect("a button");
        assert!(app.input(AppInput::Press { at, count: 1, shift: false }, &mut fonts));
        assert!(app.input(AppInput::Release { at }, &mut fonts));
        assert!(page_text(&mut app).contains("\"1\""), "{}", page_text(&mut app));
    }

    #[test]
    fn a_file_picked_in_the_desktops_dialog_reaches_the_app_that_asked() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/notepad.wasm");
        let mut app = AppTab::open(&format!("file://{path}"), Arc::new(|| {}));
        let started = Instant::now();
        while !app.poll() {
            assert!(started.elapsed() < Duration::from_secs(120), "the notepad did not come");
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut fonts = Fonts::new();
        app.draw(&mut Canvas::new(600, 800), &mut fonts, (false, Language::English), (1.0, 100));
        let State::Running(running) = &mut app.state else { panic!("{:?}", app.failure()) };
        let buttons = page::buttons(running.page().0, app.viewport);
        let (_, at) = buttons.iter().find(|(label, _)| label == "Open…").expect("Open…").clone();
        app.input(AppInput::Press { at, count: 1, shift: false }, &mut fonts);
        app.input(AppInput::Release { at }, &mut fonts);
        let asked = app.take_pick_asks();
        let [PickAsk::Open { id, types }] = &asked[..] else { panic!("{asked:?}") };
        assert_eq!(types, &["text/plain", ".txt", ".md"]);
        let data = b"Salom, dunyo".to_vec();
        app.answer_pick(*id, Picked::Opened { name: "salom.txt".to_owned(), data });
        assert!(app.tick(Instant::now()), "the answer wakes it");
        let text = page_text(&mut app);
        assert!(text.contains("Salom, dunyo") && text.contains("salom.txt"), "{text}");
    }

    /// The notepad, from `tests/apps`, running and drawn; where its text
    /// field is on the tab.
    fn notepad(fonts: &mut Fonts) -> (AppTab, (f32, f32)) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/notepad.wasm");
        let mut app = AppTab::open(&format!("file://{path}"), Arc::new(|| {}));
        let started = Instant::now();
        while !app.poll() {
            assert!(started.elapsed() < Duration::from_secs(120), "the notepad did not come");
            std::thread::sleep(Duration::from_millis(20));
        }
        app.draw(&mut Canvas::new(600, 800), fonts, (false, Language::English), (1.0, 100));
        let State::Running(running) = &mut app.state else { panic!("{:?}", app.failure()) };
        let field = running.page().0.display_list().into_iter().find_map(|item| match item {
            page::dom::paint::Item::Field { rect, .. } => Some(rect),
            _ => None,
        });
        let field = field.expect("the notepad's text");
        let at = (app.viewport.rect.x + field.x + 4.0, app.viewport.rect.y + field.y + 4.0);
        (app, at)
    }

    #[test]
    fn a_field_is_edited_copied_and_pasted_as_a_desktops() {
        let mut fonts = Fonts::new();
        let (mut app, at) = notepad(&mut fonts);
        app.input(AppInput::Press { at, count: 1, shift: false }, &mut fonts);
        app.input(AppInput::Release { at }, &mut fonts);
        app.input(AppInput::Text("salom dunyo".into()), &mut fonts);
        let word_back = crate::input::Modifiers::CONTROL_SHIFT;
        assert!(app.input(AppInput::Key(crate::input::Key::Left, word_back), &mut fonts));
        app.input(AppInput::Copy, &mut fonts);
        assert_eq!(app.take_copied(), Some(("dunyo".into(), false)));
        assert_eq!(app.abilities().map(|offered| offered.len()), Some(4), "all four");
        app.input(AppInput::Cut, &mut fonts);
        assert_eq!(app.take_copied(), Some(("dunyo".into(), false)));
        app.input(AppInput::Paste("bek".into()), &mut fonts);
        app.input(
            AppInput::Key(crate::input::Key::Home, crate::input::Modifiers::NONE),
            &mut fonts,
        );
        app.input(AppInput::Text(">".into()), &mut fonts);
        assert!(page_text(&mut app).contains("\">salom bek\""), "{}", page_text(&mut app));
    }

    #[test]
    fn a_long_press_gives_its_press_up_and_keeps_what_was_selected_for_its_menu() {
        let mut fonts = Fonts::new();
        let (mut app, at) = notepad(&mut fonts);
        app.input(AppInput::Press { at, count: 1, shift: false }, &mut fonts);
        app.input(AppInput::Release { at }, &mut fonts);
        app.input(AppInput::Text("salom".into()), &mut fonts);
        app.input(AppInput::SelectAll, &mut fonts);
        assert_eq!(app.abilities().map(|offered| offered.len()), Some(4), "all selected");
        // A finger down on the field puts the caret there; held still, it
        // is a long press: the press given up, the menu asked for.
        app.input(AppInput::Press { at, count: 1, shift: false }, &mut fonts);
        assert_eq!(app.abilities().map(|offered| offered.len()), Some(2), "caret only");
        app.input(AppInput::Cancel, &mut fonts);
        app.input(AppInput::Menu { at }, &mut fonts);
        assert_eq!(app.abilities().map(|offered| offered.len()), Some(4), "selected again");
        app.input(AppInput::Copy, &mut fonts);
        assert_eq!(app.take_copied(), Some(("salom".into(), false)));
    }

    #[test]
    fn a_caret_blinks_without_waking_the_window_over_and_over() {
        let mut fonts = Fonts::new();
        let (mut app, at) = notepad(&mut fonts);
        assert_eq!(app.next_frame(), None, "no field in focus, nothing to wake for");
        app.input(AppInput::Press { at, count: 1, shift: false }, &mut fonts);
        app.input(AppInput::Release { at }, &mut fonts);
        app.draw(&mut Canvas::new(600, 800), &mut fonts, (false, Language::English), (1.0, 100));
        app.take_redraw();
        let blink = app.next_frame().expect("the caret blinks");
        app.tick(blink);
        assert!(app.take_redraw(), "drawn at its blink");
        let next = app.next_frame().expect("and woken for the next");
        assert!(next > blink, "a time to come, not one gone");
        app.input(AppInput::Focus(false), &mut fonts);
        app.draw(&mut Canvas::new(600, 800), &mut fonts, (false, Language::English), (1.0, 100));
        assert_eq!(app.next_frame(), None, "a window not in front blinks for no one");
    }

    #[test]
    fn an_app_that_is_not_there_says_why() {
        let mut app = AppTab::open("file:///nowhere/at/all.wasm", Arc::new(|| {}));
        let started = Instant::now();
        while !app.poll() {
            assert!(started.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(&app.state, State::Failed(why) if why.contains("/nowhere/at/all.wasm")));
        app.draw(
            &mut Canvas::new(600, 400),
            &mut Fonts::new(),
            (true, Language::English),
            (2.0, 100),
        );
    }
}
