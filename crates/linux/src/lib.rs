//! The browser on Linux: a GTK 4 application whose windows hold the bar,
//! drawn by Bek's engine, over WebKitGTK's pages, one a tab.

mod input;
mod pages;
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
    let failure = Rc::clone(&failed);
    // The windows' shells, kept while their windows are open.
    let shells = Rc::new(RefCell::new(Vec::new()));
    application.connect_activate(move |application| {
        match window::open(application, &options, Rc::clone(&failure)) {
            Ok(shell) => keep(&shells, shell),
            Err(error) => {
                eprintln!("bek-browser: {error}");
                failure.set(true);
                application.quit();
            }
        }
    });
    // GTK is given no arguments: the browser reads its own.
    let status = application.run_with_args::<&str>(&[]);
    status == glib::ExitCode::SUCCESS && !failed.get()
}

/// `shell` kept in `shells` until its window closes.
fn keep(shells: &Rc<RefCell<Vec<Rc<shell::Shell>>>>, shell: Rc<shell::Shell>) {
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
