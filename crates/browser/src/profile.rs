//! What every window of the browser shares: the sites visited and kept,
//! the store and the apps installed, the settings. One for the browser,
//! read from its files when its first window opens and held by each
//! window; a window that changes it says so, and the others show it again.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use crate::apps::data_folder;
use crate::bookmarks::Bookmarks;
use crate::desktop::Desktop;
use crate::history::History;
use crate::session::{self, Session};
use crate::settings::Settings;
use crate::store::Store;
use crate::updates::Updates;

/// What the windows share.
pub struct Profile {
    pub history: History,
    pub bookmarks: Bookmarks,
    pub store: Store,
    pub settings: Settings,
    /// Whether a newer browser is out.
    pub updates: Updates,
    /// Where apps are put among the desktop's own.
    pub desktop: Desktop,
    /// How many times it has changed: a window whose pages show an older
    /// one shows it again.
    serial: u64,
    /// The open windows' sessions, by the key each was given, and where
    /// they are kept (nowhere for a test's).
    sessions: Vec<(u64, Session)>,
    next_key: u64,
    session_file: Option<PathBuf>,
}

/// A profile, as the windows hold it.
pub type Shared = Rc<RefCell<Profile>>;

thread_local! {
    /// The profile the open windows hold, while one does.
    static OPEN: RefCell<Weak<RefCell<Profile>>> = const { RefCell::new(Weak::new()) };
}

impl Profile {
    /// The profile of the windows open; read from the browser's files when
    /// there are none.
    #[must_use]
    pub fn shared() -> Shared {
        OPEN.with_borrow_mut(|open| {
            if let Some(profile) = open.upgrade() {
                return profile;
            }
            let folder = data_folder();
            let profile = Rc::new(RefCell::new(Profile {
                history: History::open(&folder),
                bookmarks: Bookmarks::open(&folder),
                store: Store::of_desktop(std::sync::Arc::new(|| {})),
                settings: Settings::load(),
                updates: Updates::of_desktop(),
                desktop: Desktop::of_this_computer(),
                serial: 0,
                sessions: Vec::new(),
                next_key: 0,
                session_file: Some(session::file()),
            }));
            *open = Rc::downgrade(&profile);
            profile
        })
    }

    /// A profile kept nowhere, of no store, with the default settings:
    /// what a test's window has.
    #[must_use]
    pub fn in_memory() -> Self {
        Self {
            history: History::in_memory(),
            bookmarks: Bookmarks::default(),
            store: Store::nowhere(),
            settings: Settings::default(),
            updates: Updates::of(None),
            desktop: Desktop::default(),
            serial: 0,
            sessions: Vec::new(),
            next_key: 0,
            session_file: None,
        }
    }

    /// A profile as [`Profile::in_memory`], but for its sessions, kept in
    /// `file`: what a test of them has.
    #[cfg(test)]
    pub(crate) fn keeping_sessions_in(file: PathBuf) -> Self {
        Self { session_file: Some(file), ..Self::in_memory() }
    }

    /// The sessions kept last, the first window's first: none for a
    /// test's profile.
    #[must_use]
    pub fn last_sessions(&self) -> Vec<Session> {
        self.session_file.as_deref().map_or_else(Vec::new, Session::read_all)
    }

    /// The open windows' sessions, in the order they opened.
    #[must_use]
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions.iter().map(|(_, session)| session.clone()).collect()
    }

    /// A key for a window that keeps its session.
    pub fn window_opened(&mut self) -> u64 {
        self.next_key += 1;
        self.next_key
    }

    /// The tabs of the window `key` now `session`: kept when they changed.
    pub fn keep_session(&mut self, key: u64, session: Session) {
        match self.sessions.iter_mut().find(|(kept, _)| *kept == key) {
            Some((_, kept)) if *kept == session => return,
            Some((_, kept)) => *kept = session,
            None => self.sessions.push((key, session)),
        }
        self.write_sessions();
    }

    /// The window `key` closed while others stay open: its tabs forgotten.
    pub fn window_closed(&mut self, key: u64) {
        self.sessions.retain(|(kept, _)| *kept != key);
        self.write_sessions();
    }

    fn write_sessions(&self) {
        if let Some(file) = &self.session_file {
            Session::keep_all(&self.sessions(), file);
        }
    }

    /// It changed: each window shows it again.
    pub fn changed(&mut self) {
        self.serial += 1;
    }

    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }
}
