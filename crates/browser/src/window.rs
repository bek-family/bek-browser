//! One browser window's logic: what each click on the bar, each key and
//! each word a page says does to its tabs and its bar, and what the
//! platform's window must then do — the effects it carries out. The
//! window is told and tells; it touches no widget itself.

mod apps;
mod commands;
mod events;
mod find;
mod keyboard;
mod launchers;
mod media;
mod pages;
mod pointer;
mod popups;
mod settings;
mod start;
mod suggestions;
mod travel;

use std::cell::{Ref, RefCell, RefMut};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use render::{Canvas, Fonts, Rect};

pub(crate) use self::commands::next_zoom;
pub use self::events::{Effect, Event, News, Outcome, Way};
use crate::address::{self, BLANK};
use crate::apps::{AppTab, Scratch, Waker};
use crate::chrome::{Chrome, Error, Finding, Frame, Shown};
use crate::downloads::Downloads;
use crate::field::Field;
use crate::field_view;
use crate::history::History;
use crate::input::{Cursor, Pointer};
use crate::language::Language;
use crate::popup::Popup;
use crate::profile::{Profile, Shared};
use crate::prompts::Prompts;
use crate::session::Session;
use crate::settings::{OnStart, Settings};
use crate::settings_page::SettingsPage;
use crate::start::StartPage;
use crate::suggest::Suggestion;
use crate::tabs::{TabId, Tabs};
use crate::window_buttons::WindowButtons;

/// What the keyboard is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Page,
    Address,
    Find,
}

/// Finding in the page: what is looked for, and how many matches there are
/// once the page has looked.
#[derive(Clone, Debug, Default)]
struct Find {
    field: Field,
    matches: Option<u32>,
}

/// A press on the bar, until it is released.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    /// A control pressed, which acts when released over it.
    Control(crate::chrome::Control),
    /// A tab held, moved along the strip once dragged far enough.
    Tab { tab: TabId, from: f32, dragging: bool },
    /// A field's text being selected by dragging across it.
    Selecting,
}

/// What has changed since the platform's window last drew it: the bar,
/// the popup, the start page.
#[derive(Clone, Copy, Debug)]
struct Redraws {
    bar: bool,
    popup: bool,
    start: bool,
}

/// A browser window: its tabs, its bar, and what the keyboard is in.
pub struct Window {
    tabs: Tabs,
    chrome: Chrome,
    fonts: Fonts,
    /// The fonts apps' pages are drawn with, their text as large as the
    /// desktop's.
    app_fonts: Fonts,
    focus: Focus,
    /// What is typed in the address field, while it has the keyboard.
    address: Option<Field>,
    /// The find row, while it is open.
    find: Option<Find>,
    /// What the input method is composing in the field with the keyboard.
    composing: String,
    prompts: Prompts,
    downloads: Downloads,
    /// What every window shares: the sites visited and kept, the store,
    /// the settings; and which of its changes this one shows.
    profile: Shared,
    seen: u64,
    /// A private window's own history, and its apps' data, gone with it.
    own_history: Option<History>,
    scratch: Option<Scratch>,
    /// The language its pages speak.
    language: Language,
    /// What the address field could go to now, and which is chosen.
    suggestions: Vec<Suggestion>,
    selected: Option<usize>,
    popup: Option<Popup>,
    /// The tabs that show apps, and the apps.
    apps: HashMap<TabId, AppTab>,
    /// Which app plays the song, which play videos.
    media: media::Media,
    /// The tabs that show the start page, and the page.
    starts: HashSet<TabId>,
    start_page: StartPage,
    /// The tabs that show the settings, and the page.
    settings_tabs: HashSet<TabId>,
    settings_page: SettingsPage,
    /// Whether it is a private window — nothing it visits is kept — and
    /// whether it is maximized.
    frame: Frame,
    /// The key its tabs are kept by for the next start; none for a private
    /// window's, or a test's.
    session: Option<u64>,
    /// The other windows of the last session, for the platform to open.
    restoring: Vec<Session>,
    waker: Waker,
    press: Option<Press>,
    cursor: Cursor,
    buttons: WindowButtons,
    /// Whether the browser is the desktop's default, as the platform says.
    default_browser: Option<bool>,
    redraws: Redraws,
    exists: fn(&Path) -> bool,
}

impl Window {
    /// A window of a tab for each address, the first in front; one blank
    /// tab for none, its field then ready to type in.
    ///
    /// # Errors
    ///
    /// When the bar cannot be built from its own files.
    ///
    /// The first window opened with no address, when the settings say so,
    /// opens the tabs left open last time instead; the other windows that
    /// were are [`Window::take_restoring`]'s. A private window keeps nothing
    /// it visits.
    pub fn new(addresses: &[String], private: bool) -> Result<Self, Error> {
        let profile = Profile::shared();
        let first = Rc::strong_count(&profile) == 1;
        let restores = first
            && addresses.is_empty()
            && !private
            && profile.borrow().settings.on_start == OnStart::Last;
        let mut sessions = if restores { profile.borrow().last_sessions() } else { Vec::new() };
        let session = (!sessions.is_empty()).then(|| sessions.remove(0));
        let addresses =
            session.as_ref().map_or_else(|| addresses.to_vec(), |kept| kept.tabs.clone());
        let mut window = Self::of(&addresses, Path::exists, profile)?;
        window.frame.private = private;
        if private {
            window.own_history = Some(History::in_memory());
            window.scratch = Some(Scratch::new());
            window.start_page.set_private(true)?;
        } else {
            window.session = Some(window.profile.borrow_mut().window_opened());
        }
        window.tabs.select_place(session.map_or(0, |kept| kept.front));
        window.restoring = sessions;
        window.refresh();
        Ok(window)
    }

    /// A window of the last session's, as [`Window::take_restoring`] gave
    /// it.
    ///
    /// # Errors
    ///
    /// When the bar cannot be built from its own files.
    pub fn restored(session: &Session) -> Result<Self, Error> {
        let mut window = Self::of(&session.tabs, Path::exists, Profile::shared())?;
        window.session = Some(window.profile.borrow_mut().window_opened());
        window.tabs.select_place(session.front);
        window.refresh();
        Ok(window)
    }

    /// A window of a tab for each address, as [`Window::new`] makes it but
    /// of a profile of its own, kept nowhere, `exists` saying which files
    /// there are: what a test makes.
    ///
    /// # Errors
    ///
    /// When the bar cannot be built from its own files.
    pub fn with_files(addresses: &[String], exists: fn(&Path) -> bool) -> Result<Self, Error> {
        Self::of(addresses, exists, Rc::new(RefCell::new(Profile::in_memory())))
    }

    fn of(addresses: &[String], exists: fn(&Path) -> bool, profile: Shared) -> Result<Self, Error> {
        let language = profile.borrow().settings.speaks();
        let tabs = tabs_of(addresses, exists, profile.borrow().settings.search.prefix());
        let mut window = Self {
            tabs,
            chrome: Chrome::new(language)?,
            fonts: Fonts::new(),
            app_fonts: Fonts::new(),
            focus: Focus::Page,
            address: None,
            find: None,
            composing: String::new(),
            prompts: Prompts::default(),
            downloads: Downloads::default(),
            profile,
            seen: 0,
            own_history: None,
            scratch: None,
            language,
            suggestions: Vec::new(),
            selected: None,
            popup: None,
            apps: HashMap::new(),
            media: media::Media::default(),
            starts: HashSet::new(),
            start_page: StartPage::new(language)?,
            settings_tabs: HashSet::new(),
            settings_page: SettingsPage::new(language)?,
            frame: Frame::default(),
            session: None,
            restoring: Vec::new(),
            waker: Arc::new(|| {}),
            press: None,
            cursor: Cursor::Default,
            buttons: WindowButtons::default(),
            default_browser: None,
            redraws: Redraws { bar: true, popup: false, start: true },
            exists,
        };
        window.refresh();
        Ok(window)
    }

    /// What the platform's window does first: each tab's page made, the
    /// first shown and given the keyboard — or, when it is blank, the field.
    pub fn start(&mut self) -> Vec<Effect> {
        let opened: Vec<(TabId, String)> =
            self.tabs.all().iter().map(|tab| (tab.id, tab.address.clone())).collect();
        let mut effects: Vec<Effect> =
            opened.iter().flat_map(|(tab, uri)| self.open_page(*tab, uri)).collect();
        let front = self.tabs.current().clone();
        effects.push(Effect::Show(front.id));
        if front.address == BLANK || front.address == address::START {
            effects.extend(self.edit_address());
        } else {
            effects.push(Effect::FocusPage(front.id));
        }
        self.refresh();
        effects
    }

    /// An event: what it changed, and what the platform's window must do.
    pub fn handle(&mut self, event: Event) -> Outcome {
        // The mouse moving over the bar changes it only now and then (a
        // new control under it, a tab dragged): the move says when.
        let moving = matches!(
            event,
            Event::Pointer { action: Pointer::Move, .. }
                | Event::PopupPointer { action: Pointer::Move, .. }
        );
        let serial = self.profile.borrow().serial();
        let mut outcome = self.dispatch(event);
        outcome.effects.extend(self.media.take_silenced());
        self.loading_again(&outcome.effects);
        if self.profile.borrow().serial() != serial {
            outcome.effects.push(Effect::Shared);
        }
        if !moving {
            self.refresh();
        }
        outcome
    }

    /// The other windows of the last session, which the platform opens
    /// with [`Window::restored`] once this one is.
    pub fn take_restoring(&mut self) -> Vec<Session> {
        std::mem::take(&mut self.restoring)
    }

    /// The tabs the platform is told to load, or to go back, forward or
    /// load again: what they show is no longer a failure.
    fn loading_again(&mut self, effects: &[Effect]) {
        for effect in effects {
            let tab = match effect {
                Effect::Load { tab, .. }
                | Effect::Go { tab, way: Way::Back | Way::Forward | Way::Reload } => *tab,
                _ => continue,
            };
            if let Some(tab) = self.tabs.get_mut(tab) {
                tab.failed = false;
            }
        }
    }

    /// The window made a phone's: one window, no desktop; its menu
    /// leaves out what only a desktop does, and its apps go on the phone's
    /// home screen.
    pub fn set_phone(&mut self) {
        self.frame.phone = true;
        self.start_page.set_phone();
        self.refresh();
    }

    /// The settings every window shares, as they are now: what the
    /// platform's window looks and blocks by.
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.profile.borrow().settings.clone()
    }

    /// The language the window's pages speak.
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// What every window shares, to read.
    fn profile(&self) -> Ref<'_, Profile> {
        self.profile.borrow()
    }

    /// What every window shares, to change: [`Profile::changed`] says it
    /// did.
    fn profile_mut(&self) -> RefMut<'_, Profile> {
        self.profile.borrow_mut()
    }

    /// Where words typed in the address field are searched for.
    fn search(&self) -> &'static str {
        self.profile().settings.search.prefix()
    }

    /// The window's pages made to show what every window shares, when it
    /// changed since they last did.
    fn follow_profile(&mut self) {
        let serial = self.profile().serial();
        if serial == self.seen {
            return;
        }
        self.seen = serial;
        self.translate();
        self.show_start();
        self.show_settings();
    }

    /// The window's pages in the language the settings say, when it is
    /// not the one they speak: each made again in it.
    fn translate(&mut self) {
        let language = self.profile().settings.speaks();
        if language == self.language {
            return;
        }
        self.language = language;
        let made = Chrome::new(language).and_then(|mut chrome| {
            chrome.show_window_buttons(&self.buttons);
            self.start_page.translate(language)?;
            self.start_page.set_private(self.frame.private)?;
            self.settings_page.translate(language)?;
            Ok(chrome)
        });
        match made {
            Ok(chrome) => self.chrome = chrome,
            Err(error) => eprintln!("bek-browser: {error}"),
        }
        if let Some(popup) = &self.popup {
            self.popup =
                popup.translated(language).map_err(|error| eprintln!("bek-browser: {error}")).ok();
        }
        for app in self.apps.values_mut() {
            app.touch();
        }
        self.title_settings();
        self.redraws.popup = true;
    }

    /// The bar drawn over the whole of `canvas`, `scale` of its pixels a
    /// pixel of the window's (2 on a high-density screen).
    pub fn draw(&mut self, canvas: &mut Canvas, dark: bool, scale: f32) {
        self.chrome.draw(canvas, &mut self.fonts, dark, scale);
    }

    /// The open popup drawn over the whole of `canvas`.
    pub fn draw_popup(&mut self, canvas: &mut Canvas, dark: bool, scale: f32) {
        if let Some(popup) = &mut self.popup {
            popup.draw(canvas, &mut self.fonts, dark, scale);
        }
    }

    /// Whether the bar has changed since it was last asked: the platform's
    /// window draws it again when it has.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraws.bar)
    }

    /// Whether the open popup has changed since it was last asked.
    pub fn take_popup_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraws.popup)
    }

    /// How tall the bar is now: taller while a row is open below the
    /// toolbar.
    #[must_use]
    pub fn bar_height(&self) -> f32 {
        self.chrome.height()
    }

    /// The tabs, in the order shown.
    #[must_use]
    pub fn tabs(&self) -> &Tabs {
        &self.tabs
    }

    /// What is being typed in the address field, while it has the keyboard.
    #[must_use]
    pub fn editing(&self) -> Option<&Field> {
        self.address.as_ref()
    }

    /// What is looked for in the page, while the find row is open.
    #[must_use]
    pub fn finding(&self) -> Option<&Field> {
        self.find.as_ref().map(|find| &find.field)
    }

    /// Where a field's caret is on the bar, by its last drawing: what an
    /// input method puts its choices beside.
    #[must_use]
    pub fn caret_area(&self) -> Option<Rect> {
        self.chrome.caret_area()
    }

    /// The bar's text, an element a line: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.chrome.outline()
    }

    /// The open popup's text: what a test reads.
    #[must_use]
    pub fn popup_outline(&self) -> Vec<String> {
        self.popup.as_ref().map_or_else(Vec::new, Popup::outline)
    }

    /// The tabs kept for the next start, when they changed.
    fn keep_session(&mut self) {
        let Some(key) = self.session else {
            return;
        };
        let tabs = self.tabs.all().iter().map(|tab| tab.address.clone()).collect();
        let front = self.tabs.place(self.tabs.current().id).unwrap_or(0);
        self.profile_mut().keep_session(key, Session { tabs, front });
    }

    fn dispatch(&mut self, event: Event) -> Outcome {
        match event {
            Event::Pointer { action, at, modifiers } => self.pointer(action, at, modifiers),
            Event::PopupPointer { action, at } => self.popup_pointer(action, at),
            Event::PopupClosed => {
                self.popup = None;
                Outcome::default()
            }
            Event::Shortcut { key, modifiers } => self.shortcut(key, modifiers),
            Event::Key { key, modifiers } => self.key(key, modifiers),
            Event::Back => self.back(),
            Event::Text(text) | Event::Pasted(text) => self.type_text(&text),
            Event::Preedit(text) => self.compose(text),
            Event::Blurred => {
                self.focus = Focus::Page;
                self.address = None;
                Outcome { effects: self.put_suggestions_away(), handled: false }
            }
            Event::Page { tab, news } => self.page_said(tab, news),
            Event::Download { id, news } => self.download_said(id, news),
            Event::Tick => self.tick(),
            Event::App { tab, input } => self.app_input(tab, input),
            Event::Picked { tab, id, picked } => self.picked(tab, id, picked),
            event @ (Event::Audio(_) | Event::VideoFrame { .. } | Event::VideoEnded(_)) => {
                self.media_said(event)
            }
            event @ (Event::TextScale(_) | Event::Maximized(_) | Event::WindowButtons(_)) => {
                self.desktop_said(event);
                Outcome::default()
            }
            Event::Open(addresses) => Outcome::taken(self.open_addresses(&addresses)),
            Event::DefaultBrowser(default) => {
                self.default_browser = default;
                self.show_settings();
                Outcome::default()
            }
        }
    }

    /// What the desktop said of the window: its text's scale, whether it
    /// is maximized, where its buttons go.
    fn desktop_said(&mut self, event: Event) {
        match event {
            Event::TextScale(scale) => self.scale_text(scale),
            Event::Maximized(maximized) => self.frame.maximized = maximized,
            Event::WindowButtons(buttons) => {
                self.chrome.show_window_buttons(&buttons);
                self.buttons = buttons;
            }
            _ => {}
        }
    }

    /// The bar, the open popup, and the pages of what every window
    /// shares, made to show the window as it is now.
    fn refresh(&mut self) {
        self.follow_profile();
        if self.focus != Focus::Address {
            self.address = None;
        }
        if self.focus == Focus::Page {
            self.composing.clear();
        }
        let current = self.tabs.current();
        let takes_back = self.apps.get_mut(&current.id).is_some_and(AppTab::takes_back);
        let ways = crate::tabs::History {
            back: current.history.back || !current.earlier.is_empty() || takes_back,
            forward: current.history.forward || !current.later.is_empty(),
        };
        let composing = self.composing.as_str();
        let address = match &self.address {
            Some(field) => line(field, true, composing),
            None => field_view::Shown::Resting(address::shown(&current.address)),
        };
        let finding = self.find.as_ref().map(|find| Finding {
            line: line(&find.field, self.focus == Focus::Find, composing),
            matches: find.matches,
        });
        let shown = Shown {
            tabs: self.tabs.all(),
            current,
            address,
            finding,
            prompt: self.prompts.shown(current.id),
            downloads: !self.downloads.is_empty(),
            open: self.popup.as_ref().map(|popup| popups::opener(popup.kind)),
            bookmarked: self.profile.borrow().bookmarks.has(&current.address),
            frame: self.frame,
            ways,
        };
        if let Err(error) = self.chrome.show(&shown) {
            // A page's title or address too long for the bar: the page
            // goes on, the bar shows what it had.
            eprintln!("bek-browser: {error}");
        }
        self.keep_session();
        self.refresh_popup();
        self.redraws.bar = true;
    }
}

/// A tab for each address, the first in front; one on the start page for
/// none. Words are searched for at `search`.
fn tabs_of(addresses: &[String], exists: fn(&Path) -> bool, search: &str) -> Tabs {
    let uris: Vec<String> = addresses
        .iter()
        .filter_map(|text| address::resolve_searching(text, exists, search))
        .collect();
    let mut tabs = Tabs::new(uris.first().map_or(address::START, String::as_str));
    for uri in uris.iter().skip(1) {
        tabs.open(uri);
    }
    tabs.select_place(0);
    tabs
}

/// `change` made to the history a window keeps what it visits in: a
/// private window's own, else every window's. Either way the windows are
/// told: their start pages show it.
fn record(profile: &Shared, own: &mut Option<History>, change: impl FnOnce(&mut History)) {
    let mut profile = profile.borrow_mut();
    change(own.as_mut().unwrap_or(&mut profile.history));
    profile.changed();
}

/// How a field shows: being edited while it has the keyboard, at rest
/// otherwise.
fn line<'a>(field: &'a Field, focused: bool, composing: &'a str) -> field_view::Shown<'a> {
    if focused {
        field_view::Shown::Editing(field, composing)
    } else {
        field_view::Shown::Resting(field.text())
    }
}

impl Drop for Window {
    /// A window closed while others stay open: its tabs forgotten. The
    /// last one closed keeps them.
    fn drop(&mut self) {
        if let Some(key) = self.session
            && Rc::strong_count(&self.profile) > 1
        {
            self.profile_mut().window_closed(key);
        }
    }
}

#[cfg(test)]
mod tests;
