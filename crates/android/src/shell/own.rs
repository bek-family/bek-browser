//! An app alone, with nothing of the browser's around it: its page from
//! the status bar down, Back its own first. The app is the core's
//! `AppWindow`, as the desktop's `--app` windows are; a touch, a key or a
//! field's menu for it go as if to a tab no browser window makes, [`OWN`],
//! and are handed to it.
//!
//! In the browser's program, an app is shown alone when its icon on the
//! phone's home screen opens it, in place of the browser, which stays
//! behind it as it was and comes back when its own icon is tapped. In the
//! store's program ([`Home::Store`]) there is no browser: the store's own
//! page is shown so, and an app opened from it over it, Back at the app's
//! root coming back to the store as it was left.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use android_activity::AndroidApp;
use browser::Event;
use browser::app_window::{AppWindow, Place, StoreEffect};
use browser::apps::{AudioAsk, PickAsk, VideoAsk};
use browser::desktop::{self, Launcher};
use browser::tabs::TabId;

use super::{Shell, Stale};
use crate::screen::Screen;

/// What is shown alone, as the touches, keys and pickers meant for it name
/// it.
pub(super) const OWN: TabId = TabId(u64::MAX);

/// The store's program, as Android names its package; any other is the
/// browser's.
const STORE_PACKAGE: &str = "io.github.bek_family.store";

/// What the program is, and begins on.
pub(super) enum Home {
    Browser,
    /// The store, and its page while an app is shown over it.
    Store(Option<Box<Own>>),
}

impl Home {
    /// What the program in `package` is.
    pub(super) fn of(package: Option<&str>) -> Self {
        if package == Some(STORE_PACKAGE) { Home::Store(None) } else { Home::Browser }
    }

    fn is_store(&self) -> bool {
        matches!(self, Home::Store(_))
    }
}

/// What a page shown alone is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum What {
    /// The store's own.
    Store,
    /// The app `target` names; whether the store opened it, and Back at
    /// its root comes back there rather than to the phone's home screen.
    App { target: String, from_store: bool },
}

/// A page shown alone: its window, what it is, whether the phone's recent
/// apps have been told its title, and whether the song that plays is its.
pub(super) struct Own {
    pub(super) window: AppWindow,
    what: What,
    titled: bool,
    sings: bool,
}

/// What a page shown alone asked of the phone since it was last asked.
struct Asks {
    copied: Option<(String, bool)>,
    picks: Vec<PickAsk>,
    songs: Vec<AudioAsk>,
    opened: Vec<String>,
    store: Vec<StoreEffect>,
}

impl Own {
    fn store(app: &AndroidApp, screen: &Screen) -> Self {
        let waker = app.create_waker();
        let window = AppWindow::store(Place::Phone, Arc::new(move || waker.wake()));
        let window = screen.keeping(window);
        // The recent apps have the store's own name already.
        Self { window, what: What::Store, titled: true, sings: false }
    }

    fn app(app: &AndroidApp, screen: &Screen, target: &str, from_store: bool) -> Self {
        let waker = app.create_waker();
        let window = AppWindow::open(target, Arc::new(move || waker.wake()));
        let window = screen.keeping(window);
        let what = What::App { target: target.to_owned(), from_store };
        Self { window, what, titled: false, sings: false }
    }

    fn is_app(&self, name: &str) -> bool {
        matches!(&self.what, What::App { target, .. } if target == name)
    }

    /// What it asked for since, `opened` the addresses among it. A video,
    /// which the phone plays none of yet, ends at once.
    fn asks(&mut self, opened: Vec<String>) -> Asks {
        let (songs, videos) = self.window.take_media_asks();
        if videos.iter().any(|ask| matches!(ask, VideoAsk::Play(_))) {
            self.window.video_ended();
        }
        self.sings |= songs.iter().any(|ask| matches!(ask, AudioAsk::Play(_)));
        Asks {
            copied: self.window.take_copied(),
            picks: self.window.take_pick_asks(),
            songs,
            opened,
            store: self.window.take_store_effects(),
        }
    }
}

impl Shell {
    /// What the activity was started for since last asked, done: the app
    /// an icon names shown alone, or what the program begins on shown
    /// again.
    pub(super) fn launched(&mut self) {
        let Some(launch) = self.java.take_launch() else {
            return;
        };
        if launch.is_empty() {
            self.show_home();
        } else if self.own.as_ref().is_none_or(|own| !own.is_app(&launch)) {
            self.show_app(&launch, false);
        }
    }

    /// The browser shown again, or the store as it was left.
    fn show_home(&mut self) {
        let front = self.own.as_ref().map(|own| own.what == What::Store);
        // There already: the browser behind no page, or the store.
        if front == self.home.is_store().then_some(true) {
            return;
        }
        self.changed_page();
        match &mut self.home {
            Home::Browser => self.own = None,
            Home::Store(behind) => {
                let store = behind
                    .take()
                    .map_or_else(|| Own::store(&self.app, &self.screen), |store| *store);
                let app = self.own.replace(store);
                self.put_away(app);
            }
        }
        self.java.task_label("");
    }

    /// The app `target` names shown alone, the browser's popup and field
    /// put away: opened from the store, or else from its own icon.
    fn show_app(&mut self, target: &str, from_store: bool) {
        if self.screen.popup.is_some() {
            self.screen.close_popup();
            self.send(Event::PopupClosed);
        }
        if self.core.editing().is_some() {
            self.send(Event::Blurred);
        }
        let app = match self.singing.take_if(|own| own.is_app(target)) {
            Some(app) => {
                let what = What::App { target: target.to_owned(), from_store };
                Own { what, titled: false, ..app }
            }
            None => Own::app(&self.app, &self.screen, target, from_store),
        };
        self.changed_page();
        let before = self.own.replace(app);
        match (&mut self.home, before) {
            (Home::Store(behind), Some(store)) if store.what == What::Store => {
                *behind = Some(Box::new(store));
            }
            (_, app) => self.put_away(app),
        }
    }

    /// An app no longer shown: its song plays on behind what is, if one
    /// does; else it ends.
    fn put_away(&mut self, app: Option<Own>) {
        if let Some(app) = app.filter(|app| app.sings && self.media.next().is_some()) {
            self.singing = Some(app);
        }
    }

    /// Another page about to be in front: the one there, told before it
    /// goes, loses the keyboard, and everything is drawn again.
    fn changed_page(&mut self) {
        let blurred = self.finger.blur();
        self.send_all(blurred);
        self.stale = Stale::ALL;
    }

    /// `event` given to the page alone when it is for it; any other handed
    /// back, for the browser. What plays is told to all.
    pub(super) fn own_event(&mut self, event: Event) -> Option<Event> {
        if let (Event::Audio(view), Some(singing)) = (&event, self.singing.as_mut()) {
            singing.window.set_audio(view.clone());
        }
        let Some(own) = self.own.as_mut() else {
            return Some(event);
        };
        match event {
            Event::App { tab: OWN, input } => {
                let opened = own.window.input(input);
                let asks = own.asks(opened);
                self.done(asks);
                None
            }
            Event::Picked { tab: OWN, id, picked } => {
                own.window.answer_pick(id, picked);
                None
            }
            Event::VideoEnded(OWN) => {
                own.window.video_ended();
                None
            }
            Event::Audio(view) => {
                own.window.set_audio(view.clone());
                Some(Event::Audio(view))
            }
            other => Some(other),
        }
    }

    /// The page alone woken: its component come, its answers in; and the
    /// app whose song plays behind it, until it ends.
    pub(super) fn own_tick(&mut self) {
        if let Some(own) = self.own.as_mut() {
            let opened = own.window.tick();
            let asks = own.asks(opened);
            self.done(asks);
        }
        if let Some(singing) = self.singing.as_mut() {
            let opened = singing.window.tick();
            let asks = singing.asks(opened);
            self.done(Asks { opened: Vec::new(), picks: Vec::new(), ..asks });
            if self.media.next().is_none() {
                self.singing = None;
            }
        }
    }

    /// When the page alone, or the app singing behind it, wants its next
    /// frame.
    pub(super) fn own_wake(&self) -> Option<Instant> {
        // Out of sight, only what sings goes on.
        let seen = self.own.iter().filter(|_| self.screen.is_seen());
        seen.chain(&self.singing).filter_map(|own| own.window.next_wake()).min()
    }

    /// What a page alone asked of the phone, done: its text copied, its
    /// pickers shown, its song played; what the store asked; and what it
    /// asked to open.
    fn done(&mut self, asks: Asks) {
        if let Some((text, secret)) = asks.copied {
            self.java.copy(&text, secret);
        }
        for ask in asks.picks {
            self.pick(OWN, ask);
        }
        for ask in asks.songs {
            let view = self.media.ask(&self.java, ask);
            self.queue.push_back(Event::Audio(view));
        }
        for effect in asks.store {
            match effect {
                StoreEffect::Open(name) => self.show_app(&name, true),
                StoreEffect::AddToHome(launcher) => self.pin(&launcher),
                StoreEffect::Browse(address) => self.java.browse(&address),
            }
        }
        if !asks.opened.is_empty() {
            self.open(asks.opened);
        }
    }

    /// What an app alone asked to open: the browser shown again to open
    /// it; with no browser, an installed app shown in its place, and a
    /// site handed to the phone's own browser.
    fn open(&mut self, addresses: Vec<String>) {
        if !self.home.is_store() {
            self.own = None;
            self.java.task_label("");
            self.stale = Stale::ALL;
            self.queue.push_back(Event::Open(addresses));
            return;
        }
        for address in addresses {
            match desktop::installed_name(&address) {
                Some(name) => self.show_app(name, true),
                None => self.java.browse(&address),
            }
        }
    }

    /// `launcher`'s app put on the phone's home screen, its icon its own
    /// picture, else its letter on its colour.
    pub(super) fn pin(&self, launcher: &Launcher) {
        let tint = launcher.tint().trim_start_matches('#');
        let color = 0xFF00_0000_u32 | u32::from_str_radix(tint, 16).unwrap_or(0x1A_73_E8);
        let color = i32::from_ne_bytes(color.to_ne_bytes());
        let picture = launcher.picture.as_deref().map(Path::to_string_lossy).unwrap_or_default();
        let app = (launcher.target.as_str(), launcher.title.as_str());
        self.java.pin_app(app, &picture, (&launcher.letter(), color));
    }

    /// The phone's Back for the page alone: whether it was taken, by the
    /// page itself, or, at its root, by the store that opened it.
    pub(super) fn own_back(&mut self) -> bool {
        let Some(own) = self.own.as_mut() else {
            return false;
        };
        if own.window.back() {
            return true;
        }
        let from_store = matches!(own.what, What::App { from_store: true, .. });
        if from_store {
            self.show_home();
        }
        from_store
    }

    /// The page alone drawn where the browser's is, when it changed; the
    /// phone's recent apps told its title once it has one.
    pub(super) fn follow_own(&mut self) {
        // Looked at each time round, not only when woken: Android may fold
        // a wake into another event, and the app would wait for one that
        // came.
        self.own_tick();
        let Some(own) = self.own.as_mut() else {
            return;
        };
        if own.window.take_redraw() || self.stale.page {
            self.screen.draw_own(&mut own.window, self.dark);
            self.stale.page = false;
        }
        if !own.titled
            && let Some(title) = own.window.title()
        {
            own.titled = true;
            self.java.task_label(title);
        }
    }
}
