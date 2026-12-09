//! A browser window: the bar, which is its title bar too, over a stack of
//! pages, one shown at a time. Built here; run by the shell.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use browser::session::Session;
use browser::window_buttons::WindowButtons;
use browser::{Event, Window, chrome};
use gtk::gdk;
use gtk::prelude::*;

use crate::shell::Shell;
use crate::{Error, Options, input, popup, shot, surface, theme};

/// The window's first size, in GTK's pixels: a laptop's screen, less the
/// desktop's own bars.
const DEFAULT_WIDTH: i32 = 1280;
const DEFAULT_HEIGHT: i32 = 800;
/// The narrowest the window goes: the toolbar's buttons and a field
/// still fit, as on a phone held upright.
const MIN_WIDTH: i32 = 400;

/// A window opened on the pages `options` name — a private one, when they
/// say so — run by its shell.
///
/// # Errors
///
/// When the bar cannot be built from its own files.
pub fn open(
    application: &gtk::Application,
    options: &Options,
    failure: Rc<Cell<bool>>,
) -> Result<Rc<Shell>, Error> {
    let core = Window::new(&options.addresses, options.private)?;
    Ok(run(application, core, options, failure))
}

/// A window of the last session's opened.
///
/// # Errors
///
/// When the bar cannot be built from its own files.
pub fn restore(
    application: &gtk::Application,
    session: &Session,
    failure: Rc<Cell<bool>>,
) -> Result<Rc<Shell>, Error> {
    Ok(run(application, Window::restored(session)?, &Options::default(), failure))
}

/// The window of `core` shown, and run by its shell.
fn run(
    application: &gtk::Application,
    mut core: Window,
    options: &Options,
    failure: Rc<Cell<bool>>,
) -> Rc<Shell> {
    core.set_waker(crate::shell::waker());
    let shot = options.shot.clone().map(|path| shot::Shot::new(path, failure));
    let mut shell = shell(application, core, shot);
    if options.private {
        shell.session = Some(webkit::NetworkSession::new_ephemeral());
    }
    let shell = Rc::new(shell);
    if let Some(session) = &shell.session {
        crate::follow_downloads(session, &shell);
    }
    crate::shell::register(&shell);
    shell.hear();
    paint_bar(&shell);
    input::listen(&shell);
    popup::listen(&shell);
    follow_window(&shell);
    follow_theme(&shell);
    shell.start();
    shell.send(Event::DefaultBrowser(crate::settings::default_browser()));
    if let Some(shot) = &shell.shot {
        shot.begin(&shell.window);
    }
    if let Some(folder) = &options.shots {
        shot::on_signal(&shell.window, folder.clone());
    }
    shell.window.present();
    shell
}

/// The windows' numbers, the next one's.
static WINDOWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The window's widgets, around the core: the bar as its title bar, the
/// pages' stack below, the popup hanging from the bar.
fn shell(application: &gtk::Application, core: Window, shot: Option<Rc<shot::Shot>>) -> Shell {
    let bar = surface::new(Some(chrome::HEIGHT as i32));
    bar.set_size_request(MIN_WIDTH, -1);
    // The bar takes the keyboard when a field asks for it, not when a tab
    // is clicked: the page keeps it then.
    bar.set_focusable(true);
    bar.set_focus_on_click(false);
    let handle = gtk::WindowHandle::builder().child(&bar).build();
    let stack = gtk::Stack::builder().hexpand(true).vexpand(true).build();
    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title("bek-browser")
        .default_width(DEFAULT_WIDTH)
        .default_height(DEFAULT_HEIGHT)
        .titlebar(&handle)
        .child(&stack)
        .build();
    let (popover, popup) = popup::new(&bar);
    Shell {
        core: RefCell::new(core),
        key: WINDOWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        window,
        bar,
        stack,
        pages: RefCell::new(HashMap::new()),
        apps: RefCell::new(HashMap::new()),
        timer: RefCell::new(None),
        adopting: RefCell::new(None),
        popover,
        popup,
        questions: RefCell::new(HashMap::new()),
        downloads: RefCell::new(HashMap::new()),
        next: Cell::new(0),
        method: gtk::IMMulticontext::new(),
        dark: Cell::new(false),
        session: None,
        shot,
    }
}

/// The bar drawn by the core, in the theme the window follows; the input
/// method told where the caret is drawn, to put its choices beside it.
fn paint_bar(shell: &Rc<Shell>) {
    let told = Rc::downgrade(shell);
    surface::paint(
        &shell.bar,
        Box::new(move |canvas, scale| {
            let Some(shell) = told.upgrade() else {
                return;
            };
            let mut core = shell.core.borrow_mut();
            core.draw(canvas, shell.dark.get(), scale);
            if let Some(caret) = core.caret_area() {
                let area = gdk::Rectangle::new(
                    caret.x as i32,
                    caret.y as i32,
                    caret.width.ceil() as i32,
                    caret.height.ceil() as i32,
                );
                shell.method.set_cursor_location(&area);
            }
        }),
    );
}

/// The core told when the window is maximized or restored, and where the
/// desktop puts the window's buttons.
fn follow_window(shell: &Rc<Shell>) {
    let told = Rc::downgrade(shell);
    shell.window.connect_maximized_notify(move |window| {
        if let Some(shell) = told.upgrade() {
            shell.send(Event::Maximized(window.is_maximized()));
        }
    });
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let told = Rc::downgrade(shell);
    let layout = move |settings: &gtk::Settings| {
        let layout = settings.gtk_decoration_layout().map(String::from);
        let buttons = layout.map_or_else(WindowButtons::default, |l| WindowButtons::parse(&l));
        if let Some(shell) = told.upgrade() {
            shell.send(Event::WindowButtons(buttons));
        }
    };
    layout(&settings);
    settings.connect_gtk_decoration_layout_notify(layout);
    let told = Rc::downgrade(shell);
    let text = move |settings: &gtk::Settings| {
        if let Some(shell) = told.upgrade() {
            shell.send(Event::TextScale(text_scale(settings.gtk_xft_dpi())));
        }
    };
    text(&settings);
    settings.connect_gtk_xft_dpi_notify(text);
}

/// How much larger than 96 dots an inch the desktop draws text: its text
/// scaling, from Xft's DPI in 1024ths (-1, or nothing sensible: 1).
pub(crate) fn text_scale(xft_dpi: i32) -> f32 {
    /// What Xft's DPI is at a text scaling of 1: 96 dots, in 1024ths.
    const NORMAL: f32 = 96.0 * 1024.0;
    let scale = xft_dpi as f32 / NORMAL;
    if (0.5..=4.0).contains(&scale) { scale } else { 1.0 }
}

/// The bar drawn again in the theme the desktop, the settings or
/// `--theme` say.
fn follow_theme(shell: &Rc<Shell>) {
    let told = Rc::downgrade(shell);
    theme::follow(move |dark| {
        if let Some(shell) = told.upgrade() {
            shell.dark.set(dark);
            shell.bar.queue_draw();
            shell.popup.queue_draw();
        }
    });
}
