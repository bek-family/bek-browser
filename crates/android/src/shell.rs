//! The browser's loop on Android: the activity's events — its window, a
//! finger, the keyboard, the system's changes — handed to the core; the
//! core's effects carried out (`effects.rs`); and the screen and the
//! keyboard made to follow the core.

mod effects;

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use android_activity::input::{InputEvent, KeyAction, KeyEvent, MotionAction, MotionEvent};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use browser::apps::AppInput;
use browser::input::{Key, Modifiers};
use browser::settings::Look;
use browser::tabs::TabId;
use browser::window_buttons::WindowButtons;
use browser::{Event, Window};

use crate::java::Java;
use crate::keyboard::{Field, Keyboard};
use crate::keys::{self, Pressed};
use crate::layout::Insets;
use crate::media::Media;
use crate::picks::Kind;
use crate::screen::Screen;
use crate::touch::{Finger, Motion, Scene};
use crate::web::Webs;

/// How long the screen's foot is measured again after the keyboard came
/// or went: it slides, and the system says where it ends.
const SETTLING: Duration = Duration::from_millis(700);
/// How often it is measured meanwhile.
const SETTLE_STEP: Duration = Duration::from_millis(50);
/// How often the system's pickers open are asked whether they closed.
const PICKING_STEP: Duration = Duration::from_millis(200);

/// What the activity said, kept until its callback has returned.
#[derive(Clone, Copy, Debug)]
enum Happened {
    /// Woken from another thread: an app's component came, an app's
    /// fetch has its answer, the store changed.
    Woken,
    /// The time the loop slept for is up.
    TimedOut,
    Window(bool),
    Resized,
    Changed,
    Input,
    Focus(bool),
    Destroyed,
}

impl Happened {
    fn of(event: &PollEvent<'_>) -> Option<Self> {
        Some(match event {
            PollEvent::Wake => Happened::Woken,
            PollEvent::Timeout => Happened::TimedOut,
            PollEvent::Main(MainEvent::InputAvailable) => Happened::Input,
            PollEvent::Main(MainEvent::InitWindow { .. }) => Happened::Window(true),
            PollEvent::Main(MainEvent::TerminateWindow { .. }) => Happened::Window(false),
            PollEvent::Main(
                MainEvent::WindowResized { .. }
                | MainEvent::ContentRectChanged { .. }
                | MainEvent::InsetsChanged { .. }
                | MainEvent::RedrawNeeded { .. },
            ) => Happened::Resized,
            PollEvent::Main(MainEvent::ConfigChanged { .. }) => Happened::Changed,
            PollEvent::Main(MainEvent::GainedFocus) => Happened::Focus(true),
            PollEvent::Main(MainEvent::LostFocus) => Happened::Focus(false),
            PollEvent::Main(MainEvent::Destroy) => Happened::Destroyed,
            _ => return None,
        })
    }
}

/// Which of the screen's parts must be drawn again.
#[derive(Clone, Copy, Debug, Default)]
struct Stale {
    bar: bool,
    page: bool,
    popup: bool,
}

impl Stale {
    const ALL: Self = Self { bar: true, page: true, popup: true };
}

/// The browser on the phone: its core, and what shows it.
pub struct Shell {
    app: AndroidApp,
    java: Java,
    core: Window,
    screen: Screen,
    finger: Finger,
    keyboard: Keyboard,
    /// The tabs whose page the core draws: an app, the start page, the
    /// settings.
    native: HashSet<TabId>,
    /// The tab whose page was drawn last.
    shown: Option<TabId>,
    stale: Stale,
    insets: Insets,
    /// Whether the phone's keyboard is up, as the system says.
    keyboard_up: bool,
    scale: f32,
    dark: bool,
    /// When the keyboard last came or went.
    settling: Option<Instant>,
    /// Whether a tap ended since the keyboard last followed.
    tapped: bool,
    /// The song the apps play.
    media: Media,
    /// The system's pickers open: for which tab, the app's number, what
    /// for.
    picking: Vec<(TabId, u32, Kind)>,
    /// The web's pages, a WebView a tab.
    webs: Webs,
    life: Life,
    /// Events effects gave, sent after the one that gave them.
    queue: VecDeque<Event>,
}

/// Where the browser is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    Running,
    /// The activity destroyed: the loop ends.
    Done,
}

/// The browser run until the activity is destroyed.
pub fn run(app: &AndroidApp) {
    let config = android_logger::Config::default().with_max_level(log::LevelFilter::Info);
    android_logger::init_once(config.with_tag("bek-browser"));
    // Nothing reads stderr on Android: a panic not logged is a silent close.
    std::panic::set_hook(Box::new(|info| log::error!("{info}")));
    let Some(mut shell) = Shell::new(app.clone()) else {
        log::error!("the browser could not start");
        return;
    };
    shell.start();
    while shell.life != Life::Done {
        let mut happened = Vec::new();
        app.poll_events(shell.timeout(), |event| happened.extend(Happened::of(&event)));
        for happening in happened {
            shell.happen(happening);
        }
        shell.follow();
    }
}

impl Shell {
    fn new(app: AndroidApp) -> Option<Self> {
        let java = Java::new(&app)?;
        browser::apps::keep_files_in(app.internal_data_path()?);
        if let Some(locale) = java.locale() {
            browser::apps::speak(&locale);
        }
        let mut core = Window::new(&[], false).map_err(|error| log::error!("{error}")).ok()?;
        core.set_phone();
        let waker = app.create_waker();
        core.set_waker(Arc::new(move || waker.wake()));
        let scale = java.density().unwrap_or(1.0);
        let keyboard = Keyboard::new(app.clone());
        Some(Self {
            app,
            java,
            core,
            screen: Screen::default(),
            finger: Finger::default(),
            keyboard,
            native: HashSet::new(),
            shown: None,
            stale: Stale::ALL,
            insets: Insets::default(),
            keyboard_up: false,
            scale,
            dark: false,
            settling: None,
            tapped: false,
            media: Media::default(),
            picking: Vec::new(),
            webs: Webs::default(),
            life: Life::Running,
            queue: VecDeque::new(),
        })
    }

    /// The window with no buttons of its own, its tabs opened; the start
    /// page left without the keyboard, which would cover half of it.
    fn start(&mut self) {
        self.send(Event::WindowButtons(WindowButtons::parse("")));
        let effects = self.core.start();
        for effect in effects {
            self.carry_out(effect);
        }
        if self.core.editing().is_some() {
            self.send(Event::Blurred);
        }
        self.restyle();
        self.java.bar_icons(!self.dark);
    }

    /// `event` handed to the core, its effects carried out, and the events
    /// they gave after it: whether the core took it.
    fn send(&mut self, event: Event) -> bool {
        let outcome = self.core.handle(event);
        for effect in outcome.effects {
            self.carry_out(effect);
        }
        while let Some(event) = self.queue.pop_front() {
            let effects = self.core.handle(event).effects;
            for effect in effects {
                self.carry_out(effect);
            }
        }
        outcome.handled
    }

    fn send_all(&mut self, events: Vec<Event>) {
        for event in events {
            self.send(event);
        }
    }

    /// How long the loop may sleep: until the core's next frame, the song's
    /// or the web page's next news, the keyboard's next step while it
    /// slides, a picker's next look.
    fn timeout(&self) -> Option<Duration> {
        let now = Instant::now();
        let sliding = self.settling.is_some_and(|since| now.duration_since(since) < SETTLING);
        let front = self.core.tabs().current().id;
        let wakes = [self.core.next_wake(), self.media.next(), self.webs.next(front)];
        let wake = wakes.into_iter().flatten().map(|at| at.saturating_duration_since(now));
        let steps =
            [sliding.then_some(SETTLE_STEP), (!self.picking.is_empty()).then_some(PICKING_STEP)];
        steps.into_iter().flatten().chain(wake).min()
    }

    fn happen(&mut self, happened: Happened) {
        match happened {
            Happened::Woken => {
                self.poll();
                self.send(Event::Tick);
            }
            Happened::TimedOut => {
                if let Some(since) = self.settling {
                    self.measure();
                    self.settling = (since.elapsed() < SETTLING).then_some(since);
                }
                self.poll();
                // The core is ticked when it asked to be: a tick redraws the
                // bar, which a song's or a web page's news need not.
                if self.core.next_wake().is_some_and(|wake| wake <= Instant::now()) {
                    self.send(Event::Tick);
                }
            }
            Happened::Window(true) => {
                if let Some(window) = self.app.native_window() {
                    self.screen.attach(window);
                }
                self.measure();
                self.stale = Stale::ALL;
            }
            Happened::Window(false) => self.screen.detach(),
            Happened::Resized => {
                self.measure();
                self.stale = Stale::ALL;
            }
            Happened::Changed => self.reconfigure(),
            Happened::Input => self.read_input(),
            Happened::Focus(focused) => {
                let blurred = if focused { Vec::new() } else { self.finger.blur() };
                self.send_all(blurred);
            }
            Happened::Destroyed => self.life = Life::Done,
        }
    }

    /// What plays told to the apps when it is time, what the web page in
    /// front said, and the pickers that closed answered.
    fn poll(&mut self) {
        // Each time asked for first, now read after it: a time asked for as
        // "now" is due.
        if self.media.next().is_some_and(|next| next <= Instant::now()) {
            let view = self.media.hear(&self.java);
            self.send(Event::Audio(view));
        }
        let front = self.core.tabs().current().id;
        if self.webs.next(front).is_some_and(|next| next <= Instant::now()) {
            let said = self.webs.news(&self.java, front);
            self.send_all(said);
        }
        let mut closed = Vec::new();
        self.picking.retain(|(tab, id, kind)| match self.java.picked(*id) {
            Some(said) => {
                let picked = crate::picks::answer(kind, &said);
                closed.push(Event::Picked { tab: *tab, id: *id, picked });
                false
            }
            None => true,
        });
        self.send_all(closed);
    }

    /// What the system covers read again.
    fn measure(&mut self) {
        if let Some((insets, keyboard_up)) = self.java.insets() {
            self.insets = insets;
            self.keyboard_up = keyboard_up;
        }
    }

    /// The system's theme, density or language changed.
    fn reconfigure(&mut self) {
        if let Some(scale) = self.java.density() {
            self.scale = scale;
        }
        if let Some(locale) = self.java.locale() {
            browser::apps::speak(&locale);
        }
        self.measure();
        self.restyle();
        self.stale = Stale::ALL;
    }

    /// The theme the settings choose, the system's when they leave it to
    /// it: everything drawn again in it, and the system's bars' icons to
    /// match.
    fn restyle(&mut self) {
        let dark = match self.core.settings().look {
            Look::System => self.java.night(),
            Look::Light => false,
            Look::Dark => true,
        };
        if dark != self.dark {
            self.dark = dark;
            self.stale = Stale::ALL;
            self.java.bar_icons(!dark);
        }
    }
}

/// Input: a finger, a key, the keyboard's text.
impl Shell {
    fn read_input(&mut self) {
        let app = self.app.clone();
        let Ok(mut events) = app.input_events_iter() else {
            return;
        };
        while events.next(|event| self.input(event)) {}
    }

    fn input(&mut self, event: &InputEvent<'_>) -> InputStatus {
        match event {
            InputEvent::MotionEvent(motion) => self.motion(motion),
            InputEvent::KeyEvent(key) => return self.key(key),
            InputEvent::TextEvent(state) => {
                let typed = self.keyboard.text(state);
                self.send_all(typed);
            }
            InputEvent::TextAction(_) => {
                let entered = self.keyboard.action();
                self.send_all(entered);
            }
            _ => return InputStatus::Unhandled,
        }
        InputStatus::Handled
    }

    /// The first finger down, moved and lifted.
    fn motion(&mut self, motion: &MotionEvent<'_>) {
        let action = match motion.action() {
            MotionAction::Down => Motion::Down,
            MotionAction::Move => Motion::Move,
            MotionAction::Up => Motion::Up,
            MotionAction::Cancel => Motion::Cancel,
            _ => return,
        };
        let pointer = motion.pointer_at_index(0);
        let at = (pointer.x(), pointer.y());
        let Some(scene) = self.scene() else {
            return;
        };
        let events = self.finger.touch(action, at, Instant::now(), &scene);
        self.tapped |= action == Motion::Up;
        if events.contains(&Event::PopupClosed) {
            // The core is told the popup closed, as a desktop's closes
            // itself: it is the platform's to take away.
            self.screen.close_popup();
            self.stale = Stale::ALL;
        }
        self.send_all(events);
    }

    /// What a touch lands on now.
    fn scene(&mut self) -> Option<Scene> {
        let layout = self.screen.layout?;
        let popup =
            self.screen.popup_rect().zip(self.screen.popup.as_ref().map(|popup| popup.grabs));
        let current = self.core.tabs().current().id;
        let page = self.native.contains(&current).then_some(current);
        let bar_typing = self.core.editing().is_some() || self.core.finding().is_some();
        Some(Scene { layout, popup, page, bar_typing })
    }

    fn key(&mut self, key: &KeyEvent<'_>) -> InputStatus {
        let Some(pressed) = keys::pressed(&self.app, key) else {
            return InputStatus::Unhandled;
        };
        match (pressed, key.action()) {
            (Pressed::Back, KeyAction::Up) => self.back(),
            (Pressed::Key(key, modifiers), KeyAction::Down) => self.key_down(key, modifiers),
            (Pressed::Character(character), KeyAction::Down) => {
                self.type_text(character.to_string());
            }
            _ => {}
        }
        InputStatus::Handled
    }

    /// Back: the phone's keyboard put away while it is up, the field
    /// keeping its caret; else the browser's Back, and when there is
    /// nowhere to go back to, the browser behind the other apps.
    fn back(&mut self) {
        self.measure();
        if self.keyboard_up {
            self.app.hide_soft_input(false);
            self.settling = Some(Instant::now());
        } else if !self.send(Event::Back) {
            self.java.to_back();
        }
    }

    /// A key: the browser's shortcut, if it is one; else the field's
    /// with the keyboard.
    fn key_down(&mut self, key: Key, modifiers: Modifiers) {
        let command = modifiers.control || modifiers.alt || self.keyboard.field().is_none();
        if command && self.send(Event::Shortcut { key, modifiers }) {
            return;
        }
        match self.keyboard.field() {
            Some(Field::App(tab, _)) => {
                self.send(Event::App { tab, input: AppInput::Key(key, modifiers) });
            }
            Some(_) => {
                self.send(Event::Key { key, modifiers });
            }
            None => {}
        }
    }

    /// Text typed on a plugged-in keyboard, to the field with the keyboard.
    fn type_text(&mut self, text: String) {
        match self.keyboard.field() {
            Some(Field::App(tab, _)) => {
                self.send(Event::App { tab, input: AppInput::Text(text) });
            }
            Some(_) => {
                self.send(Event::Text(text));
            }
            None => {}
        }
    }
}

/// Following the core: the screen laid out and drawn, the keyboard shown.
impl Shell {
    fn follow(&mut self) {
        let bar = self.core.bar_height();
        if self.screen.lay_out(bar, self.insets, self.scale) {
            self.stale = Stale::ALL;
        }
        if self.core.take_redraw() || self.stale.bar {
            self.screen.draw_bar(&mut self.core, self.dark);
            self.stale.bar = false;
        }
        self.follow_popup();
        self.follow_page();
        self.follow_web();
        self.follow_keyboard();
        self.screen.show(self.dark);
    }

    /// The web page in front shown over the page's place, unless a popup
    /// is open there, which it would cover.
    fn follow_web(&mut self) {
        let Some(layout) = self.screen.layout else {
            return;
        };
        let front = self.core.tabs().current().id;
        let covered = self.screen.popup.is_some();
        self.webs.follow(&self.java, front, layout.page(), covered);
    }

    fn follow_popup(&mut self) {
        let size = self.core.popup_size();
        let Some(popup) = &mut self.screen.popup else {
            return;
        };
        if let Some(size) = size
            && size != popup.size
        {
            popup.size = size;
            self.stale.popup = true;
        }
        if self.core.take_popup_redraw() || self.stale.popup {
            self.screen.draw_popup(&mut self.core, self.dark);
            self.stale.popup = false;
        }
    }

    fn follow_page(&mut self) {
        let tab = self.core.tabs().current().id;
        let changed = self.core.take_app_redraw() == Some(tab);
        if changed || self.stale.page || self.shown != Some(tab) {
            self.shown = Some(tab);
            let native = self.native.contains(&tab).then_some(tab);
            self.screen.draw_page(&mut self.core, native, self.dark);
            self.stale.page = false;
        }
    }

    /// The keyboard shown for the field that has it, hidden for none; and,
    /// after a tap that left it in the same field, made to forget what it
    /// held, the caret having moved.
    fn follow_keyboard(&mut self) {
        let menu = self.screen.popup.as_ref().is_some_and(|popup| popup.grabs);
        let field = if menu {
            // A menu open takes the keyboard, as on the desktop.
            None
        } else if self.core.editing().is_some() {
            Some(Field::Address)
        } else if self.core.finding().is_some() {
            Some(Field::Find)
        } else {
            let tab = self.core.tabs().current().id;
            let native = self.native.contains(&tab);
            native.then(|| self.core.app_field(tab)).flatten().map(|kind| Field::App(tab, kind))
        };
        let tapped = std::mem::take(&mut self.tapped);
        if field.is_some() && field != self.keyboard.field() {
            // A web page may hold the keyboard's focus: the field takes it.
            self.java.take_focus();
        }
        if self.keyboard.follow(field) {
            self.settling = Some(Instant::now());
        } else if tapped {
            self.keyboard.tapped();
        }
    }
}
