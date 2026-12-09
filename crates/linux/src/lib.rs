//! The browser on Linux: a GTK 4 application whose windows hold the bar,
//! drawn by Bek's engine, over WebKitGTK's pages, one a tab; and an app's
//! own window, apart from the browser's, for `--app`.

mod app_window;
mod apps;
mod copying;
mod downloads;
mod field_menu;
mod input;
mod media;
mod options;
mod pages;
mod picker;
mod popup;
mod questions;
mod settings;
mod shell;
mod shot;
mod surface;
mod theme;
mod window;

pub use options::{Options, USAGE};
pub use theme::Theme;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};

/// The browser's name on the desktop and on the session bus.
const APPLICATION_ID: &str = "io.github.bek_family.Browser";

/// Why the window could not be shown.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Chrome(#[from] browser::chrome::Error),
    #[error("the window could not be saved: {0}")]
    Shot(String),
}

/// The browser run until its last window closes, on `arguments`: whether
/// all went well. A browser already running is handed them instead, and
/// opens them in its window; one that takes shots (`alone`) runs on its own.
#[must_use]
pub fn run(arguments: &[String], alone: bool) -> bool {
    let flags = if alone {
        gio::ApplicationFlags::NON_UNIQUE | gio::ApplicationFlags::HANDLES_COMMAND_LINE
    } else {
        gio::ApplicationFlags::HANDLES_COMMAND_LINE
    };
    let application =
        gtk::Application::builder().application_id(APPLICATION_ID).flags(flags).build();
    let failed = Rc::new(Cell::new(false));
    // The windows' shells, kept while their windows are open.
    let shells: Shells = Rc::new(RefCell::new(Vec::new()));
    let (failure, kept, started) = (Rc::clone(&failed), Rc::clone(&shells), Cell::new(false));
    application.connect_command_line(move |application, line| {
        let arguments: Vec<String> =
            line.arguments().iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        let options = match Options::parse(arguments) {
            Ok(options) => options.from_folder(&line.cwd().unwrap_or_default()),
            // The program read them first, and said what was wrong.
            Err(error) => {
                eprintln!("bek-browser: {error}\n{USAGE}");
                return glib::ExitCode::FAILURE;
            }
        };
        if started.replace(true) {
            open_more(application, &options, &failure, &kept);
        } else {
            start(application, &options, &failure, &kept);
        }
        glib::ExitCode::SUCCESS
    });
    // GTK reads none of the arguments: the browser reads its own.
    let mut given = vec!["bek-browser".to_owned()];
    given.extend(arguments.iter().cloned());
    let status = application.run_with_args(&given);
    status == glib::ExitCode::SUCCESS && !failed.get()
}

/// The app `options` name (`--app`) run in a window of its own until it
/// closes: whether all went well. Started while it runs, it brings its
/// window to the front instead.
#[must_use]
pub fn run_app(options: &Options) -> bool {
    app_window::run(options)
}

/// The browser started again with `arguments`, as another program starts
/// it — through the desktop, so that the window it opens comes to the
/// front: the browser running opens the addresses it is given; `--app`
/// opens an app's own window.
pub(crate) fn launch(arguments: &[&str]) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut line = glib::shell_quote(&program).to_string_lossy().into_owned();
    for argument in arguments {
        line.push(' ');
        line.push_str(&glib::shell_quote(argument).to_string_lossy());
    }
    // A desktop entry's `%` begins a field code.
    let line = line.replace('%', "%%");
    let flags = gio::AppInfoCreateFlags::SUPPORTS_STARTUP_NOTIFICATION;
    let launched = gio::AppInfo::create_from_commandline(&line, None, flags).and_then(|program| {
        let context = gtk::gdk::Display::default().map(|display| display.app_launch_context());
        program.launch(&[], context.as_ref())
    });
    if let Err(error) = launched {
        eprintln!("bek-browser: {error}");
    }
}

/// The browser's first window opened on what `options` say — and the
/// other windows of the last session, when it restores it.
fn start(
    application: &gtk::Application,
    options: &Options,
    failure: &Rc<Cell<bool>>,
    shells: &Shells,
) {
    theme::tell(options.theme);
    settings::apply(&browser::settings::Settings::load());
    follow_session(shells);
    new_windows(application, failure, shells);
    let Some(first) = open(application, options, failure, shells) else {
        return;
    };
    let restoring = first.core.borrow_mut().take_restoring();
    for session in restoring {
        let restored = window::restore(application, &session, Rc::clone(failure));
        keep_or_fail(application, restored, failure, shells);
    }
}

/// What another start asked of the browser running: its addresses in
/// tabs of the window last used; a new window for none, or a private one.
fn open_more(
    application: &gtk::Application,
    options: &Options,
    failure: &Rc<Cell<bool>>,
    shells: &Shells,
) {
    let last = application.active_window();
    let shell = shells
        .borrow()
        .iter()
        .find(|shell| last.as_ref() == Some(shell.window.upcast_ref()))
        .cloned();
    match shell {
        Some(shell) if !options.addresses.is_empty() && !options.private => {
            shell.send(browser::Event::Open(options.addresses.clone()));
            shell.window.present();
        }
        _ => {
            let options = Options {
                addresses: options.addresses.clone(),
                private: options.private,
                ..Options::default()
            };
            open(application, &options, failure, shells);
        }
    }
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
    let (window, key) = (shell.window.clone(), shell.key);
    shells.borrow_mut().push(shell);
    window.connect_close_request(move |window| {
        if let Some(shells) = kept.upgrade() {
            shells.borrow_mut().retain(|shell| &shell.window != window);
        }
        media::forget_window(key);
        glib::Propagation::Proceed
    });
}
