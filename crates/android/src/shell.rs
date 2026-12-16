//! The browser's loop on Android: the activity's events — its window, a
//! finger, the keyboard, the system's changes — handed to the core; the
//! core's effects carried out (`effects.rs`); and the screen and the
//! keyboard made to follow the core — or the page shown alone: an app
//! opened from its icon on the home screen, or, in the store's program,
//! the store (`own.rs`).

mod effects;
mod own;

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use android_activity::input::{InputEvent, KeyAction, KeyEvent, MotionAction, MotionEvent};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use browser::apps::{Ability, AppInput, FIELD_MENU};
use browser::input::{Key, Modifiers};
use browser::settings::Look;
use browser::tabs::TabId;
use browser::window_buttons::WindowButtons;
use browser::{Event, Window};

use crate::frame;
use crate::java::Java;
use crate::keyboard::{Field, Keyboard};
use crate::keys::{self, Pressed};
use crate::layout::{Insets, Part};
use crate::media::Media;
use crate::pace::Pace;
use crate::picks::Kind;
use crate::screen::Screen;
use crate::timing;
use crate::touch::{Finger, LongPress, Motion, Scene};
use crate::web::Webs;

use self::own::{Home, OWN, Own};

/// How long the screen's foot is measured again after the keyboard came
/// or went: it slides, and the system says where it ends.
const SETTLING: Duration = Duration::from_millis(700);
/// How often it is measured meanwhile.
const SETTLE_STEP: Duration = Duration::from_millis(50);
/// How often the system's pickers open, and a field's menu, are asked
/// whether they closed.
const PICKING_STEP: Duration = Duration::from_millis(200);
const MENU_STEP: Duration = Duration::from_millis(100);
/// What `FieldMenu.java` says of a menu still open, and of none.
const MENU_OPEN: i32 = -2;
const MENU_NONE: i32 = -3;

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
    /// The activity in front again: started anew, maybe for an app alone.
    Resumed,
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
            PollEvent::Main(MainEvent::Resume { .. }) => Happened::Resumed,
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
    /// The field whose menu is open, at a long press.
    menu: Option<MenuFor>,
    /// The print of the popup shown over a web page, while one is.
    layer: Option<u64>,
    /// What the program is, and begins on: the browser, or the store.
    home: Home,
    /// The page shown alone in place of the browser: an app opened from
    /// its icon, or the store.
    own: Option<Own>,
    /// An app no longer shown whose song plays on.
    singing: Option<Own>,
    /// How fast the frames come.
    pace: Pace,
    life: Life,
    /// Events effects gave, sent after the one that gave them.
    queue: VecDeque<Event>,
}

/// Whose text field a menu is for: an app's, or the bar's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuFor {
    App(TabId),
    Bar,
}

/// Where the browser is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    /// Nothing drawn yet but that it opens: the system's picture of the
    /// start is still over the window.
    Opening,
    Running,
    /// The activity destroyed: the loop ends.
    Done,
}

/// The browser run until the activity is destroyed.
pub fn run(app: &AndroidApp) {
    let config = android_logger::Config::default().with_max_level(log::LevelFilter::Info);
    // The rasterizer warns of each empty shape it skips, at every frame.
    let filter = android_logger::FilterBuilder::new().parse("info,tiny_skia=off").build();
    android_logger::init_once(config.with_tag("bek-browser").with_filter(filter));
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

/// The browser's core, as `home` needs it: whole for the browser; for the
/// store, which shows no browser, one that keeps and fetches nothing.
fn core_of(home: &Home, app: &AndroidApp) -> Result<Window, browser::view::Error> {
    if !matches!(home, Home::Browser) {
        return Window::with_files(&[], |_| false);
    }
    let mut core = Window::new(&[], false)?;
    core.set_phone();
    let waker = app.create_waker();
    core.set_waker(Arc::new(move || waker.wake()));
    Ok(core)
}

impl Shell {
    fn new(app: AndroidApp) -> Option<Self> {
        let java = Java::new(&app)?;
        java.draw_first();
        browser::apps::keep_files_in(app.internal_data_path()?);
        if let Some(locale) = java.locale() {
            browser::apps::speak(&locale);
        }
        let home = Home::of(java.package().as_deref());
        let core = core_of(&home, &app).map_err(|error| log::error!("{error}")).ok()?;
        let scale = java.density().unwrap_or(1.0);
        let keyboard = Keyboard::new(app.clone());
        Some(Self {
            app,
            java,
            core,
            screen: Screen::new(),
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
            menu: None,
            layer: None,
            home,
            own: None,
            singing: None,
            pace: Pace::default(),
            life: Life::Opening,
            queue: VecDeque::new(),
        })
    }

    /// The window with no buttons of its own, its tabs opened; the start
    /// page left without the keyboard, which would cover half of it. The
    /// store's program has no tabs to open: `launched` shows its page.
    fn start(&mut self) {
        if matches!(self.home, Home::Browser) {
            self.send(Event::WindowButtons(WindowButtons::parse("")));
            let effects = self.core.start();
            for effect in effects {
                self.carry_out(effect);
            }
            if self.core.editing().is_some() {
                self.send(Event::Blurred);
            }
        }
        self.restyle();
        self.java.bar_icons(!self.dark);
        self.launched();
    }

    /// `event` handed to the core, its effects carried out, and the events
    /// they gave after it: whether the core took it.
    fn send(&mut self, event: Event) -> bool {
        let handled = match self.own_event(event) {
            Some(event) => {
                let outcome = self.core.handle(event);
                for effect in outcome.effects {
                    self.carry_out(effect);
                }
                outcome.handled
            }
            // The app alone's.
            None => true,
        };
        while let Some(event) = self.queue.pop_front() {
            let Some(event) = self.own_event(event) else {
                continue;
            };
            let effects = self.core.handle(event).effects;
            for effect in effects {
                self.carry_out(effect);
            }
        }
        handled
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
        let wakes =
            [self.core.next_wake(), self.media.next(), self.webs.next(front), self.own_wake()];
        let wake = wakes.into_iter().flatten().map(|at| at.saturating_duration_since(now));
        let steps = [
            sliding.then_some(SETTLE_STEP),
            (!self.picking.is_empty()).then_some(PICKING_STEP),
            self.menu.is_some().then_some(MENU_STEP),
        ];
        let held = self.finger.long_press_due().map(|at| at.saturating_duration_since(now));
        self.pace.sleep(steps.into_iter().flatten().chain(wake).chain(held).min(), now)
    }

    fn happen(&mut self, happened: Happened) {
        match happened {
            Happened::Woken => {
                self.poll();
                self.own_tick();
                self.send(Event::Tick);
            }
            Happened::TimedOut => self.timed_out(),
            Happened::Window(true) => {
                if let Some(window) = self.app.native_window() {
                    self.screen.attach(window);
                }
                self.measure();
                self.stale = Stale::ALL;
            }
            Happened::Window(false) => self.screen.detach(),
            Happened::Resized => {
                if let Some(window) = self.app.native_window() {
                    self.screen.resize(&window);
                }
                self.measure();
                self.stale = Stale::ALL;
            }
            Happened::Changed => self.reconfigure(),
            Happened::Input => self.read_input(),
            Happened::Focus(focused) => {
                let blurred = if focused { Vec::new() } else { self.finger.blur() };
                self.send_all(blurred);
            }
            Happened::Resumed => {
                self.screen.timing.set(self.java.logs(timing::TAG));
                self.launched();
                if let Some(own) = &mut self.own {
                    own.window.came_back();
                }
            }
            Happened::Destroyed => self.life = Life::Done,
        }
    }

    /// The time the loop slept for is up: the keyboard's foot measured
    /// while it slides, what is due asked about, and the core and the app
    /// alone ticked when they asked to be — a tick redraws the bar, which a
    /// song's or a web page's news need not.
    fn timed_out(&mut self) {
        if let Some(since) = self.settling {
            self.measure();
            self.settling = (since.elapsed() < SETTLING).then_some(since);
        }
        self.poll();
        if self.core.next_wake().is_some_and(|wake| wake <= Instant::now()) {
            self.send(Event::Tick);
        }
        if self.own_wake().is_some_and(|wake| wake <= Instant::now()) {
            self.own_tick();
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
        self.poll_menu();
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

/// A text field's menu, at a long press.
impl Shell {
    /// The finger held still made a long press, if it is time: the menu of
    /// the field under it shown, with what may be done there — an app's
    /// field's, or the bar's while it is typed in.
    fn long_press(&mut self) {
        let Some(scene) = self.scene() else {
            return;
        };
        let Some((events, press)) = self.finger.long_press(Instant::now(), &scene) else {
            return;
        };
        self.send_all(events);
        let Some((target, offered)) = self.offered(press) else {
            return;
        };
        let language =
            self.own.as_ref().map_or_else(|| self.core.language(), |own| own.window.language());
        let labels = FIELD_MENU.map(|(_, words)| language.text(words).to_owned());
        let enabled = FIELD_MENU.map(|(ability, _)| offered.contains(&ability));
        self.java.field_menu(press.at, &labels, &enabled);
        self.menu = Some(target);
    }

    /// Whose menu a long press opens, and what it offers; none where no
    /// text field is.
    fn offered(&mut self, press: LongPress) -> Option<(MenuFor, Vec<Ability>)> {
        match (press.part, press.tab) {
            (Part::Page, Some(OWN)) => {
                Some((MenuFor::App(OWN), self.own.as_mut()?.window.abilities()?))
            }
            (Part::Page, Some(tab)) => Some((MenuFor::App(tab), self.core.app_abilities(tab)?)),
            (Part::Bar, _) if self.core.editing().is_some() || self.core.finding().is_some() => {
                Some((MenuFor::Bar, FIELD_MENU.map(|(ability, _)| ability).to_vec()))
            }
            _ => None,
        }
    }

    /// The field's menu asked what became of it: the item chosen done.
    fn poll_menu(&mut self) {
        let Some(target) = self.menu else {
            return;
        };
        let chosen = self.java.menu_chosen().unwrap_or(MENU_NONE);
        if chosen == MENU_OPEN {
            return;
        }
        self.menu = None;
        let Some((ability, _)) = usize::try_from(chosen).ok().and_then(|item| FIELD_MENU.get(item))
        else {
            return;
        };
        let event = match target {
            MenuFor::App(tab) => {
                let input = match ability {
                    Ability::Cut => AppInput::Cut,
                    Ability::Copy => AppInput::Copy,
                    Ability::SelectAll => AppInput::SelectAll,
                    Ability::Paste => AppInput::Paste(self.java.paste().unwrap_or_default()),
                };
                Event::App { tab, input }
            }
            MenuFor::Bar => {
                let letter = match ability {
                    Ability::Cut => 'x',
                    Ability::Copy => 'c',
                    Ability::Paste => 'v',
                    Ability::SelectAll => 'a',
                };
                Event::Key { key: Key::Character(letter), modifiers: Modifiers::CONTROL }
            }
        };
        self.send(event);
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
        if self.own.is_some() {
            return Some(Scene { layout, popup: None, page: Some(OWN), bar_typing: false });
        }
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
    /// keeping its caret; else the page alone's Back, or the browser's; and
    /// when there is nowhere to go back to, the home screen.
    fn back(&mut self) {
        self.measure();
        if self.keyboard_up {
            self.app.hide_soft_input(false);
            self.settling = Some(Instant::now());
        } else if self.own.is_some() {
            if !self.own_back() {
                self.java.to_back();
            }
        } else if !self.send(Event::Back) {
            self.java.to_back();
        }
    }

    /// A key: the browser's shortcut, if it is one; else the field's
    /// with the keyboard.
    fn key_down(&mut self, key: Key, modifiers: Modifiers) {
        // The app alone has no browser to take shortcuts.
        let command = self.own.is_none()
            && (modifiers.control || modifiers.alt || self.keyboard.field().is_none());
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
        let begun = Instant::now();
        // Looked for after whatever woke the loop: a finger held still
        // still sends moves, so the time it is due may never time out.
        self.long_press();
        let alone = self.own.is_some();
        let bar = if alone { 0.0 } else { self.core.bar_height() };
        if self.screen.lay_out(bar, self.insets, self.scale) {
            self.stale = Stale::ALL;
        }
        if alone {
            self.follow_own();
        } else {
            if self.core.take_redraw() || self.stale.bar {
                self.screen.draw_bar(&mut self.core, self.dark);
                self.stale.bar = false;
            }
            self.follow_popup();
            self.follow_page();
        }
        self.follow_web();
        self.follow_keyboard();
        let shown = self.screen.show(self.dark);
        if let Some(foot) = shown.foot {
            self.java.foot(foot);
        }
        if shown.frame {
            self.java.drew(begun.elapsed());
            let open = self.own.as_ref().is_none_or(|own| own.window.is_open());
            if open && self.life == Life::Opening {
                self.life = Life::Running;
                self.java.opened();
            }
        }
        if let Some(hurry) = self.pace.went_round(shown.frame, Instant::now()) {
            self.java.hurry(hurry);
        }
    }

    /// The web page in front shown over the page's place; a popup of the
    /// bar open over it shown in the layer above it, sent again each time
    /// it is drawn otherwise.
    fn follow_web(&mut self) {
        let Some(layout) = self.screen.layout else {
            return;
        };
        let front = self.core.tabs().current().id;
        // The app alone covers the browser's pages.
        let shown = self.own.is_none().then_some(front);
        self.webs.follow(&self.java, shown, layout.page());
        let over =
            self.screen.popup_pixels().filter(|_| shown.is_some_and(|tab| self.webs.has(tab)));
        match over {
            Some((rect, rgba)) => {
                let print =
                    frame::print(rgba) ^ u64::from(rect.x.to_bits()) ^ u64::from(rect.y.to_bits());
                if self.layer != Some(print) {
                    self.java.popup_show(rect, rgba);
                    self.layer = Some(print);
                }
            }
            None => {
                if self.layer.take().is_some() {
                    self.java.popup_hide();
                }
            }
        }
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
        let field = if let Some(own) = self.own.as_mut() {
            own.window.field_kind().map(|kind| Field::App(OWN, kind))
        } else if menu {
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
