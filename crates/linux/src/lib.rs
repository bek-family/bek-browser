//! The browser's window on Linux: a GTK 4 application whose window holds
//! the bar, drawn by Bek's engine, over a WebKitGTK view of the page.

mod shot;
mod surface;
mod theme;
mod window;

pub use theme::Theme;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};

/// The browser's name on the desktop and on the session bus.
const APPLICATION_ID: &str = "io.github.bek_family.Browser";

/// What the browser was started with.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The page to open: a URI. `about:blank` when there is none.
    pub address: Option<String>,
    /// Save the window as a PNG here once the page has loaded, and end.
    pub shot: Option<PathBuf>,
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
    application.connect_activate(move |application| {
        if let Err(error) = window::open(application, &options, Rc::clone(&failure)) {
            eprintln!("bek-browser: {error}");
            failure.set(true);
            application.quit();
        }
    });
    // GTK is given no arguments: the browser reads its own.
    let status = application.run_with_args::<&str>(&[]);
    status == glib::ExitCode::SUCCESS && !failed.get()
}
