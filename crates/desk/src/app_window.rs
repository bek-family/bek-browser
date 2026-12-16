//! An app in a window of its own (`--app`), and the store's, whose page is
//! an app too: a GTK window whose title bar is the desktop's own, over a
//! surface the core's [`AppWindow`] draws. It runs as an application of
//! its own, named as its entry among the desktop's apps is, so that the
//! desktop shows it as that app; starting it again brings its window to
//! the front. What it asks to open outside itself is its program's to do.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use browser::app_window::{AppWindow, Shortcut, StoreEffect};
use browser::apps::{AppInput, Waker};
use browser::settings::Settings;
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::{Theme, copying, keys, media, page, picker, program, shots, surface, text, theme};

/// An app's window's first size, in GTK's pixels: its page, as wide as the
/// phone's, and a laptop's screen high; and the smallest it goes.
const APP_SIZE: (i32, i32) = (600, 860);
const APP_SMALLEST: (i32, i32) = (360, 400);
/// Who its app's song and video are owned by: the window, alone in its
/// program.
const OWNER: media::Owner = (0, 0);
/// The mouse's Back button, at its side.
const BUTTON_BACK: u32 = 8;

/// A window around an app: how the desktop knows it, and how it looks.
#[derive(Clone, Debug)]
pub struct Frame {
    /// The name its program goes by on the desktop and on the session bus.
    pub id: String,
    pub bar: Bar,
    /// Its first size and its smallest, in GTK's pixels.
    pub size: (i32, i32),
    pub smallest: (i32, i32),
    pub theme: Theme,
    /// Saved into this folder each time SIGUSR1 comes, when it names one.
    pub shots: Option<PathBuf>,
}

/// What a window's title bar says and holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bar {
    /// An app's: its title, what it was opened by until it says one, and
    /// Back.
    App(String),
    /// A title of the window's own, whatever its page's is, and no Back:
    /// the page has its own.
    Titled(String),
}

impl Frame {
    /// The window of the app `target` names, in `theme`.
    #[must_use]
    pub fn of_app(target: &str, theme: Theme) -> Self {
        Self {
            id: browser::desktop::id(target),
            bar: Bar::App(target.to_owned()),
            size: APP_SIZE,
            smallest: APP_SMALLEST,
            theme,
            shots: None,
        }
    }
}

/// What the window's page asks of its program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// What an app asked to open: an address, or another app's name.
    Address(String),
    /// What the store's page asked.
    Store(StoreEffect),
}

/// What carries out what a window's page asked.
type Carry = Box<dyn Fn(&gtk::Window, Asked)>;

/// The app's window, around the core.
struct AppShell {
    core: RefCell<AppWindow>,
    window: gtk::ApplicationWindow,
    area: gtk::DrawingArea,
    /// Whether its title is the app's.
    titled_by_app: bool,
    carry: Carry,
    /// The timer for the frame the app asked for.
    timer: RefCell<Option<glib::SourceId>>,
    dark: Cell<bool>,
}

thread_local! {
    /// The window, while it is open: what a waker from another thread
    /// ticks, on the thread GTK runs on.
    static OPEN: RefCell<Option<Rc<AppShell>>> = const { RefCell::new(None) };
}

/// The window `frame` describes, around the core `core` makes, run until it
/// closes: whether all went well. Started while it runs, it brings its
/// window to the front instead. `carry` does what its page asks.
#[must_use]
pub fn run(
    frame: Frame,
    core: impl Fn(Waker) -> AppWindow + 'static,
    carry: impl Fn(&gtk::Window, Asked) + 'static,
) -> bool {
    // X11 names a window's class after the program: the entry's name.
    glib::set_prgname(Some(frame.id.as_str()));
    let application = gtk::Application::builder()
        .application_id(&frame.id)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let carry: Cell<Option<Carry>> = Cell::new(Some(Box::new(carry)));
    application.connect_command_line(move |application, _| {
        match (OPEN.with_borrow(Clone::clone), carry.take()) {
            (Some(shell), _) => shell.window.present(),
            (None, Some(carry)) => open(application, &frame, core(waker()), carry),
            (None, None) => {}
        }
        glib::ExitCode::SUCCESS
    });
    application.run_with_args(&[program::name()]) == glib::ExitCode::SUCCESS
}

/// The window opened around `core`, in the theme the settings say, unless
/// `frame` names one.
fn open(application: &gtk::Application, frame: &Frame, core: AppWindow, carry: Carry) {
    let settings = Settings::load();
    theme::tell(frame.theme);
    theme::choose(settings.look);
    let shell = build(application, frame, core, carry);
    OPEN.set(Some(Rc::clone(&shell)));
    shell.window.connect_close_request(|_| {
        OPEN.set(None);
        glib::Propagation::Proceed
    });
    paint(&shell);
    match frame.bar {
        Bar::App(_) => back_button(&shell, settings.speaks().text("Back")),
        Bar::Titled(_) => mouse_back(&shell),
    }
    let told = Rc::downgrade(&shell);
    let sink: page::Sink = Rc::new(move |input| {
        if let Some(shell) = told.upgrade() {
            shell.send(input);
        }
    });
    page::listen(&shell.area, &sink, &Rc::new(fields(&shell)));
    shortcuts(&shell);
    follow_desktop(&shell);
    follow_sound(&shell);
    if let Some(folder) = &frame.shots {
        shots::on_signal(&shell.window, folder.clone());
    }
    shell.window.present();
    shell.area.grab_focus();
    shell.follow(Vec::new());
}

/// The window's widgets, around `core`: the desktop's title bar over the
/// app's surface.
fn build(
    application: &gtk::Application,
    frame: &Frame,
    core: AppWindow,
    carry: Carry,
) -> Rc<AppShell> {
    let area = surface::new(None);
    let (Bar::App(title) | Bar::Titled(title)) = &frame.bar;
    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title(title)
        .default_width(frame.size.0)
        .default_height(frame.size.1)
        .titlebar(&gtk::HeaderBar::new())
        .child(&area)
        .build();
    window.set_size_request(frame.smallest.0, frame.smallest.1);
    Rc::new(AppShell {
        core: RefCell::new(core),
        window,
        area,
        titled_by_app: matches!(frame.bar, Bar::App(_)),
        carry,
        timer: RefCell::new(None),
        dark: Cell::new(false),
    })
}

/// Back on the window's title bar, `words` its tooltip.
fn back_button(shell: &Rc<AppShell>, words: &str) {
    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.set_tooltip_text(Some(words));
    let told = Rc::downgrade(shell);
    back.connect_clicked(move |_| {
        if let Some(shell) = told.upgrade() {
            shell.back();
        }
    });
    let bar = shell.window.titlebar().and_downcast::<gtk::HeaderBar>();
    if let Some(bar) = bar {
        bar.pack_start(&back);
    }
}

/// The mouse's own Back button, where the title bar has none.
fn mouse_back(shell: &Rc<AppShell>) {
    let gesture = gtk::GestureClick::builder().button(BUTTON_BACK).build();
    let told = Rc::downgrade(shell);
    gesture.connect_pressed(move |_, _, _, _| {
        if let Some(shell) = told.upgrade() {
            shell.back();
        }
    });
    shell.area.add_controller(gesture);
}

/// What the window's surface asks its core about the app's fields.
fn fields(shell: &Rc<AppShell>) -> page::Fields {
    let (told, asked) = (Rc::downgrade(shell), Rc::downgrade(shell));
    page::Fields {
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

/// The app told what plays, until its window closes.
fn follow_sound(shell: &Rc<AppShell>) {
    let told = Rc::downgrade(shell);
    media::listen(Box::new(move |view| {
        let Some(shell) = told.upgrade() else {
            return false;
        };
        shell.core.borrow_mut().set_audio(view.clone());
        shell.follow(Vec::new());
        true
    }));
}

impl AppShell {
    /// What a person did handed to the app.
    fn send(self: &Rc<Self>, input: AppInput) {
        let asked = self.core.borrow_mut().input(input);
        self.follow(asked);
    }

    /// Back, as the app's page takes it.
    fn back(self: &Rc<Self>) {
        self.core.borrow_mut().back();
        self.follow(Vec::new());
    }

    /// Woken: the app answers what it has to.
    fn tick(self: &Rc<Self>) {
        let asked = self.core.borrow_mut().tick();
        self.follow(asked);
    }

    /// The window made to follow the app: what it asked to open, copied
    /// and picked seen to, its title shown, its page drawn again when it
    /// changed, woken for the frame it asks for.
    fn follow(self: &Rc<Self>, addresses: Vec<String>) {
        let effects = self.core.borrow_mut().take_store_effects();
        let asked = addresses.into_iter().map(Asked::Address);
        for asked in asked.chain(effects.into_iter().map(Asked::Store)) {
            (self.carry)(self.window.upcast_ref(), asked);
        }
        self.play();
        let copied = self.core.borrow_mut().take_copied();
        if let Some((text, secret)) = copied {
            copying::copy(&self.window, &text, secret);
        }
        self.pick();
        let mut core = self.core.borrow_mut();
        let title = core.title().filter(|_| self.titled_by_app).map(str::to_owned);
        let (redraw, wake) = (core.take_redraw(), core.next_wake());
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

    /// The desktop's file dialogs the app asked for shown, what became of
    /// each handed back to it.
    fn pick(self: &Rc<Self>) {
        let picks = self.core.borrow_mut().take_pick_asks();
        for ask in picks {
            let told = Rc::downgrade(self);
            let done = move |id, picked| {
                if let Some(shell) = told.upgrade() {
                    shell.core.borrow_mut().answer_pick(id, picked);
                    shell.follow(Vec::new());
                }
            };
            picker::show(self.window.upcast_ref(), ask, Box::new(done));
        }
    }

    /// What the app asked of the sound and of its video, played; what
    /// plays, and its video's frames, handed back to it.
    fn play(self: &Rc<Self>) {
        let (sounds, films) = self.core.borrow_mut().take_media_asks();
        for ask in sounds {
            media::audio(OWNER, ask);
        }
        for ask in films {
            let told = Rc::downgrade(self);
            let seen = move |seen| {
                let Some(shell) = told.upgrade() else {
                    return;
                };
                match seen {
                    media::Seen::Frame { width, height, rgba } => {
                        shell.core.borrow_mut().put_video_frame(width, height, rgba);
                    }
                    media::Seen::Ended => shell.core.borrow_mut().video_ended(),
                }
                shell.follow(Vec::new());
            };
            media::video(OWNER, ask, Rc::new(seen));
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
        let modifiers = keys::modifiers(state);
        let key = keys::shortcut_key(controller, keyval, keycode, modifiers);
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
    let told = Rc::downgrade(shell);
    text::follow(move |scale| {
        if let Some(shell) = told.upgrade() {
            shell.core.borrow_mut().set_text_scale(scale);
            shell.follow(Vec::new());
        }
    });
}

/// What wakes the window from another thread: a tick, on GTK's thread.
fn waker() -> Waker {
    Arc::new(|| {
        glib::MainContext::default().invoke_with_priority(glib::Priority::DEFAULT, || {
            if let Some(shell) = OPEN.with_borrow(Clone::clone) {
                shell.tick();
            }
        });
    })
}
