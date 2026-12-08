//! A tab whose page is a Bek app: a WebAssembly component fetched (a file
//! or a URL) and compiled on a thread of its own, started by bek-sdk's
//! apphost as the phone starts it, its page drawn by Bek's engine in a
//! column as wide as the phone's page, in the middle of the tab. Until it
//! runs, the tab says it is opening it, or why it could not.

mod desk;
mod input;
mod load;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use apphost::{App, Manifest};
use page::Viewport;
use render::{Canvas, Color, Fonts, Rect};

pub use self::desk::{data_folder, locale};
pub use self::input::AppInput;
pub use self::load::engine;
use crate::view::View;

/// How wide an app's page is: the phone's page (536 pixels, the screen of
/// the phone in QEMU without its bars), whatever the window's width.
pub const COLUMN: f32 = 536.0;
/// What is around the column, in each theme: Bek UI's ground.
const LIGHT_GROUND: Color = Color::rgb(0xF2_F3_F7);
const DARK_GROUND: Color = Color::rgb(0x0E_0E_12);

const STATUS: &str = include_str!("../ui/app-status.html");
const STATUS_STYLE: &str = include_str!("../ui/app-status.css");

/// What wakes the platform's window from another thread: an app's
/// component has come, an app's fetch has its answer.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// Where an app is in its life.
enum State {
    /// Its component being fetched and compiled.
    Loading(Receiver<Result<Vec<u8>, String>>),
    Running(Box<App>),
    Failed(String),
}

/// An app's tab.
pub struct AppTab {
    uri: String,
    state: State,
    /// Its title, once its manifest is read.
    title: Option<String>,
    /// What a finger, or a held button, is doing to the page.
    drag: page::Drag,
    pressed: Option<input::Press>,
    viewport: Viewport,
    /// How many of the canvas's pixels a pixel of the window's is.
    device: f32,
    dark: bool,
    redraw: bool,
    waker: Waker,
    /// What the person lets it do, for an app installed from the store.
    allowed: Option<Vec<String>>,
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
        coming: Receiver<Result<Vec<u8>, String>>,
        allowed: Option<Vec<String>>,
        waker: Waker,
    ) -> Self {
        let state = State::Loading(coming);
        let viewport = Viewport::new(Rect::new(0.0, 0.0, 0.0, 0.0), false);
        Self {
            uri: uri.to_owned(),
            state,
            title: None,
            drag: page::Drag::default(),
            pressed: None,
            viewport,
            device: 1.0,
            dark: false,
            redraw: true,
            waker,
            allowed,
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
        self.state = match component.and_then(|bytes| self.start(&bytes)) {
            Ok(app) => State::Running(Box::new(app)),
            Err(error) => State::Failed(error),
        };
        self.update();
        self.redraw = true;
        true
    }

    /// The app updated if it has something to answer (a frame it asked
    /// for, a fetch answered): whether its page changed.
    pub fn tick(&mut self, now: Instant) -> bool {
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
            State::Running(app) => app.next_frame(),
            _ => None,
        }
    }

    /// The tab drawn over the whole of `canvas`, `device` of its pixels a
    /// pixel of the window's and the page `zoom` percent large: the app's
    /// page in its column, or what the tab says until it runs.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        fonts: &mut Fonts,
        dark: bool,
        (device, zoom): (f32, u16),
    ) {
        if dark != self.dark {
            self.dark = dark;
            self.theme_changed();
        }
        self.device = device;
        canvas.clear(if dark { DARK_GROUND } else { LIGHT_GROUND });
        let scale = device * f32::from(zoom) / 100.0;
        let (width, height) = (canvas.width() as f32, canvas.height() as f32);
        let column = (COLUMN * scale).min(width);
        let rect = Rect::new(((width - column) / 2.0).floor(), 0.0, column, height);
        self.viewport = Viewport { scale, ..Viewport::new(rect, dark) };
        match &mut self.state {
            State::Running(app) => {
                let (document, images) = app.page();
                page::draw(document, self.viewport, canvas, fonts, images);
            }
            State::Loading(_) => draw_status(canvas, fonts, (dark, device), None),
            State::Failed(why) => draw_status(canvas, fonts, (dark, device), Some(why)),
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

    /// The app's title, once its manifest is read.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The app started again from its component, its store kept.
    #[must_use]
    pub fn reloaded(&self) -> Self {
        Self::allowed(&self.uri, self.allowed.clone(), Arc::clone(&self.waker))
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

    /// An address the app asked to open (`open-app`).
    pub fn take_open_request(&mut self) -> Option<String> {
        match &mut self.state {
            State::Running(app) => app.take_open_request(),
            _ => None,
        }
    }

    fn start(&mut self, bytes: &[u8]) -> Result<App, String> {
        let manifest = Manifest::of_component(bytes).ok();
        let (locale, language) = locale();
        self.title = manifest.as_ref().map(|manifest| manifest.title(&language).to_owned());
        let waker = Arc::clone(&self.waker);
        let setup =
            desk::setup(manifest.as_ref(), self.allowed.as_deref(), (&locale, self.dark), waker);
        let engine = engine()?;
        App::start(&engine, bytes, setup).map_err(|error| error.to_string())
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
            let (_, language) = locale();
            app.set_system(desk::system(self.dark, &language));
            app.refresh();
            self.update();
        }
    }
}

/// What a tab says until its app runs: that it is opening, or why it
/// could not be opened.
fn draw_status(
    canvas: &mut Canvas,
    fonts: &mut Fonts,
    (dark, scale): (bool, f32),
    failure: Option<&str>,
) {
    let Ok(mut view) = View::new(STATUS, STATUS_STYLE) else {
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
    use std::time::{Duration, Instant};

    use super::*;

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
            State::Loading(_) => String::new(),
        }
    }

    #[test]
    fn an_app_opens_in_a_column_and_a_click_is_a_tap() {
        let (mut app, mut fonts) = (counter(), Fonts::new());
        assert_eq!(app.title(), Some("Counter"));
        let mut canvas = Canvas::new(900, 700);
        app.draw(&mut canvas, &mut fonts, false, (1.0, 100));
        assert_eq!(app.viewport.rect, Rect::new(182.0, 0.0, COLUMN, 700.0), "in the middle");
        assert!(page_text(&mut app).contains("\"0\""));
        let State::Running(running) = &mut app.state else { unreachable!() };
        let (_, at) = page::buttons(running.page().0, app.viewport).pop().expect("a button");
        assert!(app.input(AppInput::Press { at }, &mut fonts));
        assert!(app.input(AppInput::Release { at }, &mut fonts));
        assert!(page_text(&mut app).contains("\"1\""), "{}", page_text(&mut app));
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
        app.draw(&mut Canvas::new(600, 400), &mut Fonts::new(), true, (2.0, 100));
    }
}
