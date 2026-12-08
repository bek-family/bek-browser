//! One browser window's logic: what each click on the bar, each key and
//! each word a page says does to its tabs and its bar, and what the
//! platform's window must then do — the effects it carries out. The
//! window is told and tells; it touches no widget itself.

mod apps;
mod commands;
mod events;
mod find;
mod keyboard;
mod pages;
mod pointer;
mod popups;
mod start;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use render::{Canvas, Fonts, Rect};

pub use self::events::{Effect, Event, News, Outcome, Way};
use crate::address::{self, BLANK};
use crate::apps::{AppTab, Waker};
use crate::chrome::{Chrome, Error, Finding, Shown};
use crate::downloads::Downloads;
use crate::field::Field;
use crate::field_view;
use crate::input::{Cursor, Pointer};
use crate::popup::Popup;
use crate::prompts::Prompts;
use crate::start::StartPage;
use crate::store::Store;
use crate::tabs::{TabId, Tabs};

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
    popup: Option<Popup>,
    /// The tabs that show apps, and the apps.
    apps: HashMap<TabId, AppTab>,
    /// The tabs that show the start page, the page, and the store it shows.
    starts: HashSet<TabId>,
    start_page: StartPage,
    store: Store,
    waker: Waker,
    press: Option<Press>,
    cursor: Cursor,
    maximized: bool,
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
    pub fn new(addresses: &[String]) -> Result<Self, Error> {
        Self::with_files(addresses, Path::exists)
    }

    /// As [`Window::new`], `exists` saying which files there are.
    ///
    /// # Errors
    ///
    /// When the bar cannot be built from its own files.
    pub fn with_files(addresses: &[String], exists: fn(&Path) -> bool) -> Result<Self, Error> {
        let uris: Vec<String> =
            addresses.iter().filter_map(|text| address::resolve(text, exists)).collect();
        let mut tabs = Tabs::new(uris.first().map_or(address::START, String::as_str));
        for uri in uris.iter().skip(1) {
            tabs.open(uri);
        }
        tabs.select_place(0);
        let mut window = Self {
            tabs,
            chrome: Chrome::new()?,
            fonts: Fonts::new(),
            app_fonts: Fonts::new(),
            focus: Focus::Page,
            address: None,
            find: None,
            composing: String::new(),
            prompts: Prompts::default(),
            downloads: Downloads::default(),
            popup: None,
            apps: HashMap::new(),
            starts: HashSet::new(),
            start_page: StartPage::new()?,
            store: Store::of_desktop(Arc::new(|| {})),
            waker: Arc::new(|| {}),
            press: None,
            cursor: Cursor::Default,
            maximized: false,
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
        let outcome = self.dispatch(event);
        if !moving {
            self.refresh();
        }
        outcome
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
            Event::Text(text) | Event::Pasted(text) => self.type_text(&text),
            Event::Preedit(text) => self.compose(text),
            Event::Blurred => {
                self.focus = Focus::Page;
                self.address = None;
                Outcome::default()
            }
            Event::Page { tab, news } => self.page_said(tab, news),
            Event::Download { id, news } => self.download_said(id, news),
            Event::Tick => self.tick(),
            Event::TextScale(scale) => {
                self.scale_text(scale);
                Outcome::default()
            }
            Event::App { tab, input } => self.app_input(tab, input),
            Event::Maximized(maximized) => {
                self.maximized = maximized;
                Outcome::default()
            }
            Event::WindowButtons(buttons) => {
                self.chrome.show_window_buttons(&buttons);
                Outcome::default()
            }
        }
    }

    /// The bar, and the open popup, made to show the window as it is now.
    fn refresh(&mut self) {
        if self.focus != Focus::Address {
            self.address = None;
        }
        if self.focus == Focus::Page {
            self.composing.clear();
        }
        let current = self.tabs.current();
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
            maximized: self.maximized,
        };
        if let Err(error) = self.chrome.show(&shown) {
            // A page's title or address too long for the bar: the page
            // goes on, the bar shows what it had.
            eprintln!("bek-browser: {error}");
        }
        self.refresh_popup();
        self.redraws.bar = true;
    }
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

#[cfg(test)]
mod tests;
