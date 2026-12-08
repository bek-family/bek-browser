//! The browser on Linux: a GTK 4 application whose windows hold the bar,
//! drawn by Bek's engine, over WebKitGTK's pages, one a tab.

mod apps;
mod downloads;
mod input;
mod pages;
mod popup;
mod questions;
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
    /// Light or dark: the desktop's unless told.
    pub theme: Theme,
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
        follow_session(&kept);
        open(application, &options, &failure, &kept);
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
) {
    match window::open(application, options, Rc::clone(failure)) {
        Ok(shell) => keep(shells, shell),
        Err(error) => {
            eprintln!("bek-browser: {error}");
            failure.set(true);
            application.quit();
        }
    }
}

/// `app.new-window`, which the menu and Ctrl+N ask for: a blank window.
fn new_windows(application: &gtk::Application, failure: &Rc<Cell<bool>>, shells: &Shells) {
    let action = gio::SimpleAction::new("new-window", None);
    let (failure, shells) = (Rc::clone(failure), Rc::clone(shells));
    let told = application.downgrade();
    action.connect_activate(move |_, _| {
        if let Some(application) = told.upgrade() {
            open(&application, &Options::default(), &failure, &shells);
        }
    });
    application.add_action(&action);
}

/// What the pages share: their sites' icons kept, and each download told
/// to the window whose page began it.
fn follow_session(shells: &Shells) {
    let Some(session) = webkit::NetworkSession::default() else {
        return;
    };
    if let Some(data) = session.website_data_manager() {
        data.set_favicons_enabled(true);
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
