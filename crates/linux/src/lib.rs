//! The browser on Linux: a GTK 4 application whose windows hold the bar,
//! drawn by Bek's engine, over WebKitGTK's pages, one a tab.

mod apps;
mod downloads;
mod input;
mod pages;
mod popup;
mod questions;
mod settings;
mod shell;
mod shot;
mod surface;
mod theme;
mod window;

pub use theme::Theme;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};

/// The browser's name on the desktop and on the session bus.
const APPLICATION_ID: &str = "io.github.bek_family.Browser";

/// What the browser was started with.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The pages to open, a tab each: URIs, files, hosts or words to search
    /// for. One blank tab when there are none.
    pub addresses: Vec<String>,
    /// Save the window as a PNG here once the pages have loaded, and end.
    pub shot: Option<PathBuf>,
    /// Save the window into this folder each time SIGUSR1 comes.
    pub shots: Option<PathBuf>,
    /// Light or dark: as the settings say unless told.
    pub theme: Theme,
    /// A private window: nothing it visits kept.
    pub private: bool,
}

/// Why the window could not be shown.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Chrome(#[from] browser::chrome::Error),
    #[error("the window could not be saved: {0}")]
    Shot(String),
}

/// The browser run until its last window closes: whether all went well.
#[must_use]
pub fn run(options: Options) -> bool {
    let application = gtk::Application::builder()
        .application_id(APPLICATION_ID)
        // One browser per start until B5 hands links to the running one.
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let failed = Rc::new(Cell::new(false));
    // The windows' shells, kept while their windows are open.
    let shells: Shells = Rc::new(RefCell::new(Vec::new()));
    let (failure, kept) = (Rc::clone(&failed), Rc::clone(&shells));
    application.connect_activate(move |application| {
        theme::tell(options.theme);
        settings::apply(&browser::settings::Settings::load());
        follow_session(&kept);
        if let Some(first) = open(application, &options, &failure, &kept) {
            let restoring = first.core.borrow_mut().take_restoring();
            for session in restoring {
                keep_or_fail(
                    application,
                    window::restore(application, &session, Rc::clone(&failure)),
                    &failure,
                    &kept,
                );
            }
        }
        new_windows(application, &failure, &kept);
    });
    // GTK is given no arguments: the browser reads its own.
    let status = application.run_with_args::<&str>(&[]);
    status == glib::ExitCode::SUCCESS && !failed.get()
}

/// The windows' shells, kept while their windows are open.
type Shells = Rc<RefCell<Vec<Rc<shell::Shell>>>>;

/// A window opened on what `options` say, and kept.
fn open(
    application: &gtk::Application,
    options: &Options,
    failure: &Rc<Cell<bool>>,
    shells: &Shells,
) -> Option<Rc<shell::Shell>> {
    let opened = window::open(application, options, Rc::clone(failure));
    keep_or_fail(application, opened, failure, shells)
}

/// The window opened kept; the browser ended when it could not be.
fn keep_or_fail(
    application: &gtk::Application,
    opened: Result<Rc<shell::Shell>, Error>,
    failure: &Rc<Cell<bool>>,
    shells: &Shells,
) -> Option<Rc<shell::Shell>> {
    match opened {
        Ok(shell) => {
            keep(shells, Rc::clone(&shell));
            Some(shell)
        }
        Err(error) => {
            eprintln!("bek-browser: {error}");
            failure.set(true);
            application.quit();
            None
        }
    }
}

/// `app.new-window` and `app.new-private-window`, which the menu, Ctrl+N
/// and Ctrl+Shift+N ask for: a window on the start page.
fn new_windows(application: &gtk::Application, failure: &Rc<Cell<bool>>, shells: &Shells) {
    for (name, private) in [("new-window", false), ("new-private-window", true)] {
        let action = gio::SimpleAction::new(name, None);
        let (failure, shells) = (Rc::clone(failure), Rc::clone(shells));
        let told = application.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(application) = told.upgrade() {
                let options = Options { private, ..Options::default() };
                open(&application, &options, &failure, &shells);
            }
        });
        application.add_action(&action);
    }
}

/// A private window's downloads told to it.
fn follow_downloads(session: &webkit::NetworkSession, shell: &Rc<shell::Shell>) {
    let told = Rc::downgrade(shell);
    session.connect_download_started(move |_, download| {
        if let Some(shell) = told.upgrade() {
            downloads::follow(&shell, download);
        }
    });
}

/// What the pages share: their cookies and their sites' icons kept from
/// one start to the next (WebKit keeps cookies only in memory unless told
/// where), and each download told to the window whose page began it.
fn follow_session(shells: &Shells) {
    let Some(session) = webkit::NetworkSession::default() else {
        return;
    };
    if let Some(data) = session.website_data_manager() {
        data.set_favicons_enabled(true);
    }
    if let Some(cookies) = session.cookie_manager() {
        let file = browser::apps::data_folder().join("cookies.sqlite");
        cookies.set_persistent_storage(
            &file.to_string_lossy(),
            webkit::CookiePersistentStorage::Sqlite,
        );
    }
    let shells = Rc::downgrade(shells);
    session.connect_download_started(move |_, download| {
        let Some(shells) = shells.upgrade() else {
            return;
        };
        let page = download.web_view();
        let shells = shells.borrow();
        let owner = page.and_then(|page| shells.iter().find(|shell| shell.tab_of(&page).is_some()));
        if let Some(shell) = owner.or_else(|| shells.first()) {
            downloads::follow(shell, download);
        }
    });
}

/// `shell` kept in `shells` until its window closes.
fn keep(shells: &Shells, shell: Rc<shell::Shell>) {
    let kept = Rc::downgrade(shells);
    let window = shell.window.clone();
    shells.borrow_mut().push(shell);
    window.connect_close_request(move |window| {
        if let Some(shells) = kept.upgrade() {
            shells.borrow_mut().retain(|shell| &shell.window != window);
        }
        glib::Propagation::Proceed
    });
}
