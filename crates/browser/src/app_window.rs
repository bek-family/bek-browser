//! An app in a window of its own, as its entry among the desktop's apps
//! opens it (`bek-browser --app <name or address>`, [`crate::desktop`]):
//! its page, and nothing of the browser's but the title bar the
//! platform's window gives it — its title, and a Back button. An app
//! installed is opened by its name, let do what the store's page lets it;
//! another, by its address. What the app asks to open goes to the browser.

use std::path::Path;

use apphost::{AudioAsk, AudioView, PickAsk, Picked, VideoAsk};
use std::sync::Arc;
use std::time::Instant;

use page::Change;
use render::{Canvas, Fonts};

use crate::address;
use crate::apps::{self, Ability, AppInput, AppTab, NOT_INSTALLED, Waker};
use crate::desktop;
use crate::input::{Key, Modifiers};
use crate::keys::{self, Command};
use crate::language::Language;
use crate::settings::Settings;
use crate::store::installed::Shelf;
use crate::store_window::StoreSide;
pub use crate::store_window::{Place, StoreEffect};
use crate::tabs::NORMAL_ZOOM;

/// What the window says when the address it was given is a web page's.
pub const NOT_AN_APP: &str = "{address} is a web page, not an app";

/// What a key did in an app's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// It is the app's: none of the window's shortcuts.
    None,
    /// The window took it: Back, Reload, a zoom.
    Taken,
    /// The window is to close (Ctrl+W).
    Close,
}

/// The app, and how its window draws it.
pub struct AppWindow {
    app: AppTab,
    fonts: Fonts,
    language: Language,
    /// How large its page is drawn, in percent.
    zoom: u16,
    waker: Waker,
    /// The store behind the app, when it is the Store's.
    store: Option<Box<StoreSide>>,
}

/// The Store app: `store-app/` built by `cargo xtask store-app`.
const STORE_APP: &[u8] = include_bytes!("../assets/store.wasm");

impl AppWindow {
    /// The Bek Store, in the language the settings speak; `place` says
    /// what it does with the apps it installs.
    #[must_use]
    pub fn store(place: Place, waker: Waker) -> Self {
        let language = Settings::load().speaks();
        let app = AppTab::carried(STORE_APP, language, Arc::clone(&waker));
        let store = Some(Box::new(StoreSide::new(place, language, &waker)));
        Self { app, fonts: Fonts::new(), language, zoom: NORMAL_ZOOM, waker, store }
    }

    /// Whether the window shows its app, or why it cannot, and no longer
    /// that it is opening it: when the platform's own picture of a start
    /// gives way to it.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.app.is_open()
    }

    /// What the store asked of the platform since it was last asked.
    pub fn take_store_effects(&mut self) -> Vec<StoreEffect> {
        self.store.as_mut().map(|store| store.take_effects()).unwrap_or_default()
    }

    /// The store and its app brought together, when the app is the
    /// Store's.
    fn follow_store(&mut self) {
        if let Some(store) = &mut self.store {
            store.follow(&mut self.app);
        }
    }

    /// The app `target` names opened — an installed app's name, or an
    /// app's address — its window's words in the language the settings
    /// speak. `waker` wakes the platform's window from another thread: the
    /// component has come, a fetch has its answer.
    #[must_use]
    pub fn open(target: &str, waker: Waker) -> Self {
        let language = Settings::load().speaks();
        Self::of(target, &Shelf::open(apps::data_folder()), language, waker)
    }

    fn of(target: &str, shelf: &Shelf, language: Language, waker: Waker) -> Self {
        let told = Arc::clone(&waker);
        let Some(name) = desktop::installed_name(target) else {
            let uri = address::resolve(target, Path::exists).unwrap_or_default();
            let app = AppTab::open(&uri, told);
            return Self {
                app,
                fonts: Fonts::new(),
                language,
                zoom: NORMAL_ZOOM,
                waker,
                store: None,
            };
        };
        let app = if let (Some(kept), Some(source)) = (shelf.find(name), shelf.source(name)) {
            AppTab::allowed(&source, Some(kept.allowed.clone()), told)
        } else {
            let why = language.text(NOT_INSTALLED).replace("{name}", name);
            AppTab::failed(target, &why, told)
        };
        Self { app, fonts: Fonts::new(), language, zoom: NORMAL_ZOOM, waker, store: None }
    }

    /// The app's title, once its manifest is read.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.app.title()
    }

    /// The window's page drawn over the whole of `canvas`, `scale` of its
    /// pixels a pixel of the window's: what that changed on it.
    pub fn draw(&mut self, canvas: &mut Canvas, dark: bool, scale: f32) -> Change {
        self.app.draw(canvas, &mut self.fonts, (dark, self.language), (scale, self.zoom))
    }

    /// The window's page kept by the platform as it is drawn, in the
    /// screen's own memory, which each [`AppWindow::draw`] then changes as
    /// it says.
    #[must_use]
    pub fn kept_elsewhere(mut self) -> Self {
        self.app.keep_elsewhere();
        self
    }

    /// What the menu of the app's text field in focus may offer; none,
    /// with no text field in focus.
    pub fn abilities(&mut self) -> Option<Vec<Ability>> {
        self.app.abilities()
    }

    /// What the app's text field in focus takes; none, with no text field
    /// in focus.
    pub fn field_kind(&mut self) -> Option<apps::FieldKind> {
        self.app.field_kind()
    }

    /// Whether the pointer is over a text field of the app.
    pub fn over_text(&mut self) -> bool {
        self.app.over_text()
    }

    /// The language the window speaks.
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// What a person did to the app: the addresses it asked to open, for
    /// the browser to.
    pub fn input(&mut self, input: AppInput) -> Vec<String> {
        self.app.input(input, &mut self.fonts);
        self.follow_store();
        self.app.take_open_request().into_iter().collect()
    }

    /// Woken: the component that has come started, or the app answering
    /// what it has to. The addresses it asked to open, for the browser to.
    pub fn tick(&mut self) -> Vec<String> {
        if !self.app.poll() {
            self.app.tick(Instant::now());
        }
        self.follow_store();
        if self.app.is_page() {
            let uri = self.app.uri().to_owned();
            let why = self.language.text(NOT_AN_APP).replace("{address}", &uri);
            self.app = AppTab::failed(&uri, &why, Arc::clone(&self.waker));
        }
        self.app.take_open_request().into_iter().collect()
    }

    /// The file picker the app asked for (`pick`), for the platform's
    /// window to show the desktop's.
    pub fn take_pick_asks(&mut self) -> Vec<PickAsk> {
        self.app.take_pick_asks()
    }

    /// What became of the app's picker `id`, which it reads at its next
    /// update.
    pub fn answer_pick(&mut self, id: u32, picked: Picked) {
        self.app.answer_pick(id, picked);
    }

    /// What the app asked of the sound, and of its video, since it was
    /// last asked: for the platform's window to play.
    pub fn take_media_asks(&mut self) -> (Vec<AudioAsk>, Vec<VideoAsk>) {
        self.app.take_media_asks()
    }

    /// What the app copied since it was last asked: its text, and whether
    /// it is secret.
    pub fn take_copied(&mut self) -> Option<(String, bool)> {
        self.app.take_copied()
    }

    /// What plays now, for the app to follow.
    pub fn set_audio(&mut self, view: AudioView) {
        self.app.set_audio(view);
    }

    /// A frame of the app's video, `width` by `height`, straight RGBA.
    pub fn put_video_frame(&mut self, width: u32, height: u32, rgba: Vec<u8>) {
        self.app.put_video_frame(width, height, rgba);
    }

    /// The app's video ended, or could not play.
    pub fn video_ended(&mut self) {
        self.app.video_ended();
    }

    /// When the app wants its next frame, if it does.
    #[must_use]
    pub fn next_wake(&self) -> Option<Instant> {
        let store = self.store.as_ref().and_then(|store| store.next_wake());
        self.app.next_frame().into_iter().chain(store).min()
    }

    /// The window in front again, after others: the store looks at once
    /// whether the network it missed is there.
    pub fn came_back(&mut self) {
        if let Some(store) = &mut self.store {
            store.came_back();
        }
    }

    /// Whether the page changed since it was last asked.
    pub fn take_redraw(&mut self) -> bool {
        self.app.take_redraw()
    }

    /// The app's Back, as the phone's: whether its page took it.
    pub fn back(&mut self) -> bool {
        let taken = self.app.back();
        self.follow_store();
        taken
    }

    /// `key` with `modifiers`, if it is one of the window's shortcuts: the
    /// browser's keys for Back, Reload, zoom, and closing.
    pub fn shortcut(&mut self, key: Key, modifiers: Modifiers) -> Shortcut {
        match keys::command(key, modifiers) {
            Some(Command::Back) => {
                self.app.back();
            }
            Some(Command::Reload) => match &mut self.store {
                Some(store) => {
                    store.refresh();
                    self.follow_store();
                }
                None => self.app = self.app.reloaded(),
            },
            Some(Command::CloseTab) => return Shortcut::Close,
            Some(command @ (Command::ZoomIn | Command::ZoomOut)) => {
                self.zoom = crate::window::next_zoom(self.zoom, command == Command::ZoomIn);
                self.app.touch();
            }
            Some(Command::ZoomReset) => {
                self.zoom = NORMAL_ZOOM;
                self.app.touch();
            }
            _ => return Shortcut::None,
        }
        Shortcut::Taken
    }

    /// The app's text drawn `scale` times as large as its page says, as
    /// the desktop's text is.
    pub fn set_text_scale(&mut self, scale: f32) {
        self.fonts.set_text_scale(scale);
        self.app.touch();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn started(window: &mut AppWindow) {
        let begun = Instant::now();
        while window.title().is_none() {
            assert!(begun.elapsed() < Duration::from_secs(120), "the app did not come");
            window.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn an_app_by_its_address_opens_and_keys_are_the_windows_or_the_apps() {
        let counter = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/counter.wasm");
        let mut window =
            AppWindow::of(counter, &Shelf::default(), Language::English, Arc::new(|| {}));
        started(&mut window);
        assert_eq!(window.title(), Some("Counter"));
        let mut canvas = Canvas::new(560, 800);
        window.draw(&mut canvas, false, 1.0);
        assert_eq!(window.shortcut(Key::Character('='), Modifiers::CONTROL), Shortcut::Taken);
        assert_eq!(window.zoom, 110);
        assert_eq!(window.shortcut(Key::Character('w'), Modifiers::CONTROL), Shortcut::Close);
        assert_eq!(window.shortcut(Key::Character('t'), Modifiers::CONTROL), Shortcut::None);
        assert_eq!(window.shortcut(Key::Character('a'), Modifiers::NONE), Shortcut::None);
    }

    #[test]
    fn an_app_not_installed_says_so_in_the_windows_language() {
        let mut window =
            AppWindow::of("notes", &Shelf::default(), Language::Uzbek, Arc::new(|| {}));
        window.tick();
        assert_eq!(window.title(), None);
        window.draw(&mut Canvas::new(400, 300), true, 1.0);
        assert_eq!(window.app.failure(), Some("notes oʻrnatilmagan"));
    }
}
