//! An app in a window of its own (`bek-browser --app`): a GTK window whose
//! title bar is the desktop's own, with the app's title and a Back button,
//! over a surface the core's [`AppWindow`] draws. It runs as an
//! application of its own, named as the app's entry among the desktop's
//! apps is, so that the desktop shows it as that app, not as the browser;
//! starting it again brings its window to the front.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use browser::app_window::{AppWindow, Shortcut};
use browser::apps::AppInput;
use browser::settings::Settings;
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::{Options, Theme, apps, input, surface, theme};

/// The window's first size, in GTK's pixels: an app's page, as wide as
/// the phone's, and a laptop's screen high.
const DEFAULT_WIDTH: i32 = 600;
const DEFAULT_HEIGHT: i32 = 860;
/// Who its app's song and video are owned by: the window, alone in its
/// program.
const OWNER: crate::media::Owner = (0, 0);
/// The smallest the window goes.
const MIN_WIDTH: i32 = 360;
const MIN_HEIGHT: i32 = 400;

/// The app's window, around the core.
struct AppShell {
    core: RefCell<AppWindow>,
    window: gtk::ApplicationWindow,
    area: gtk::DrawingArea,
    /// The timer for the frame the app asked for.
    timer: RefCell<Option<glib::SourceId>>,
    dark: Cell<bool>,
}

thread_local! {
    /// The window, while it is open: what a waker from another thread
    /// ticks, on the thread GTK runs on.
    static OPEN: RefCell<Option<Rc<AppShell>>> = const { RefCell::new(None) };
}

/// The app `options` name run in its window until the window closes:
/// whether all went well. Started while it runs, it brings its window to
/// the front instead.
pub fn run(options: &Options) -> bool {
    let target = options.app.clone().unwrap_or_default();
    let id = browser::desktop::id(&target);
    // X11 names a window's class after the program: the entry's name.
    glib::set_prgname(Some(id.as_str()));
    let application = gtk::Application::builder()
        .application_id(&id)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let told = options.theme;
    application.connect_command_line(move |application, _| {
        match OPEN.with_borrow(Clone::clone) {
            Some(shell) => shell.window.present(),
            None => open(application, &target, told),
        }
        glib::ExitCode::SUCCESS
    });
    application.run_with_args(&["bek-browser"]) == glib::ExitCode::SUCCESS
}

/// The window opened on `target`'s app, in the theme the settings say,
/// unless `--theme` named one.
fn open(application: &gtk::Application, target: &str, told: Theme) {
    let settings = Settings::load();
    theme::tell(told);
    theme::choose(settings.look);
    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.set_tooltip_text(Some(settings.speaks().text("Back")));
    let shell = build(application, target, &back);
    OPEN.set(Some(Rc::clone(&shell)));
    shell.window.connect_close_request(|_| {
        OPEN.set(None);
        glib::Propagation::Proceed
    });
    paint(&shell);
    let told = Rc::downgrade(&shell);
    back.connect_clicked(move |_| {
        if let Some(shell) = told.upgrade() {
            shell.core.borrow_mut().back();
            shell.follow(Vec::new());
        }
    });
    let told = Rc::downgrade(&shell);
    let sink: apps::Sink = Rc::new(move |input| {
        if let Some(shell) = told.upgrade() {
            shell.send(input);
        }
    });
    apps::listen(&shell.area, &sink, &Rc::new(fields(&shell)));
    shortcuts(&shell);
    follow_desktop(&shell);
    let told = Rc::downgrade(&shell);
    crate::media::listen(Box::new(move |view| {
        let Some(shell) = told.upgrade() else {
            return false;
        };
        shell.core.borrow_mut().set_audio(view.clone());
        shell.follow(Vec::new());
        true
    }));
    shell.window.present();
    shell.area.grab_focus();
    shell.follow(Vec::new());
}

/// What the window's surface asks its core about the app's fields.
fn fields(shell: &Rc<AppShell>) -> apps::Fields {
    let (told, asked) = (Rc::downgrade(shell), Rc::downgrade(shell));
    apps::Fields {
        menu: Box::new(move || {
            let shell = told.upgrade()?;
            let mut core = shell.core.try_borrow_mut().ok()?;
            let language = core.language();
            core.abilities().map(|abilities| (abilities, language))
        }),
        over_text: Box::new(move || {
            let Some(shell) = asked.upgrade() else {
                return false;
            };
            shell.core.try_borrow_mut().is_ok_and(|mut core| core.over_text())
        }),
    }
}

/// The window's widgets, around the core of `target`'s app: the
/// desktop's title bar, `back` on it, over the app's surface.
fn build(application: &gtk::Application, target: &str, back: &gtk::Button) -> Rc<AppShell> {
    let header = gtk::HeaderBar::new();
    header.pack_start(back);
    let area = surface::new(None);
    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title(target)
        .default_width(DEFAULT_WIDTH)
        .default_height(DEFAULT_HEIGHT)
        .titlebar(&header)
        .child(&area)
        .build();
    window.set_size_request(MIN_WIDTH, MIN_HEIGHT);
    Rc::new(AppShell {
        core: RefCell::new(AppWindow::open(target, waker())),
        window,
        area,
        timer: RefCell::new(None),
        dark: Cell::new(false),
    })
}

impl AppShell {
    /// What a person did handed to the app.
    fn send(self: &Rc<Self>, input: AppInput) {
        let asked = self.core.borrow_mut().input(input);
        self.follow(asked);
    }

    /// Woken: the app answers what it has to.
    fn tick(self: &Rc<Self>) {
        let asked = self.core.borrow_mut().tick();
        self.follow(asked);
    }

    /// The window made to follow the app: what it asked to open sent to
    /// the browser, its title shown, its page drawn again when it changed,
    /// woken for the frame it asks for.
    fn follow(self: &Rc<Self>, asked: Vec<String>) {
        for address in asked {
            crate::launch(&[&address]);
        }
        self.play();
        let copied = self.core.borrow_mut().take_copied();
        if let Some((text, secret)) = copied {
            crate::copying::copy(&self.window, &text, secret);
        }
        let picks = self.core.borrow_mut().take_pick_asks();
        for ask in picks {
            let told = Rc::downgrade(self);
            let done = move |id, picked| {
                if let Some(shell) = told.upgrade() {
                    shell.core.borrow_mut().answer_pick(id, picked);
                    shell.follow(Vec::new());
                }
            };
            crate::picker::show(self.window.upcast_ref(), ask, Box::new(done));
        }
        let mut core = self.core.borrow_mut();
        let title = core.title().map(str::to_owned);
        let redraw = core.take_redraw();
        let wake = core.next_wake();
        drop(core);
        if let Some(title) = title
            && self.window.title().as_deref() != Some(title.as_str())
        {
            self.window.set_title(Some(&title));
        }
        if redraw {
            self.area.queue_draw();
        }
        self.wake_at(wake);
    }

    /// What the app asked of the sound and of its video, played; what
    /// plays, and its video's frames, handed back to it.
    fn play(self: &Rc<Self>) {
        let (sounds, films) = self.core.borrow_mut().take_media_asks();
        for ask in sounds {
            crate::media::audio(OWNER, ask);
        }
        for ask in films {
            let told = Rc::downgrade(self);
            let seen = move |seen| {
                let Some(shell) = told.upgrade() else {
                    return;
                };
                match seen {
                    crate::media::Seen::Frame { width, height, rgba } => {
                        shell.core.borrow_mut().put_video_frame(width, height, rgba);
                    }
                    crate::media::Seen::Ended => shell.core.borrow_mut().video_ended(),
                }
                shell.follow(Vec::new());
            };
            crate::media::video(OWNER, ask, Rc::new(seen));
        }
    }

    /// A tick at `wake`, the frame the app asked for; the one asked before
    /// given up.
    fn wake_at(self: &Rc<Self>, wake: Option<Instant>) {
        if let Some(timer) = self.timer.borrow_mut().take() {
            timer.remove();
        }
        let Some(wake) = wake else {
            return;
        };
        let told = Rc::downgrade(self);
        let timer = glib::timeout_add_local_once(
            wake.saturating_duration_since(Instant::now()),
            move || {
                if let Some(shell) = told.upgrade() {
                    shell.timer.borrow_mut().take();
                    shell.tick();
                }
            },
        );
        self.timer.replace(Some(timer));
    }
}

/// The surface drawn by the core, in the theme the window follows.
fn paint(shell: &Rc<AppShell>) {
    let told = Rc::downgrade(shell);
    surface::paint(
        &shell.area,
        Box::new(move |canvas, scale| {
            if let Some(shell) = told.upgrade() {
                shell.core.borrow_mut().draw(canvas, shell.dark.get(), scale);
            }
        }),
    );
}

/// The window's own keys, seen before the app: Back, Reload, zoom,
/// closing.
fn shortcuts(shell: &Rc<AppShell>) {
    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let told = Rc::downgrade(shell);
    controller.connect_key_pressed(move |controller, keyval, keycode, state| {
        let modifiers = input::modifiers(state);
        let key = input::shortcut_key(controller, keyval, keycode, modifiers);
        let (Some(shell), Some(key)) = (told.upgrade(), key) else {
            return glib::Propagation::Proceed;
        };
        let done = shell.core.borrow_mut().shortcut(key, modifiers);
        match done {
            Shortcut::None => return glib::Propagation::Proceed,
            Shortcut::Taken => shell.follow(Vec::new()),
            Shortcut::Close => shell.window.close(),
        }
        glib::Propagation::Stop
    });
    shell.window.add_controller(controller);
}

/// The desktop's theme and text size followed as they change.
fn follow_desktop(shell: &Rc<AppShell>) {
    let told = Rc::downgrade(shell);
    theme::follow(move |dark| {
        if let Some(shell) = told.upgrade() {
            shell.dark.set(dark);
            shell.area.queue_draw();
        }
    });
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let told = Rc::downgrade(shell);
    let text = move |settings: &gtk::Settings| {
        if let Some(shell) = told.upgrade() {
            let scale = crate::window::text_scale(settings.gtk_xft_dpi());
            shell.core.borrow_mut().set_text_scale(scale);
            shell.follow(Vec::new());
        }
    };
    text(&settings);
    settings.connect_gtk_xft_dpi_notify(text);
}

/// What wakes the window from another thread: a tick, on GTK's thread.
fn waker() -> browser::apps::Waker {
    Arc::new(|| {
        glib::MainContext::default().invoke_with_priority(glib::Priority::DEFAULT, || {
            if let Some(shell) = OPEN.with_borrow(Clone::clone) {
                shell.tick();
            }
        });
    })
}
