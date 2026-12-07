//! One browser window's logic: what each click on the bar, each key and
//! each word a page says does to its tabs and its bar, and what the
//! platform's window must then do — the effects it carries out. The
//! window is told and tells; it touches no widget itself.

mod keyboard;
mod pointer;

use std::path::Path;

use render::{Canvas, Fonts};

use crate::address::{self, BLANK};
use crate::chrome::{AddressView, Chrome, Error};
use crate::field::Field;
use crate::input::{Cursor, Key, Modifiers, Pointer};
use crate::tabs::{TabId, Tabs};
use crate::window_buttons::{WindowButton, WindowButtons};

/// What happened, as the platform's window tells it.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The mouse over the bar, at a place on it.
    Pointer { action: Pointer, at: (f32, f32), modifiers: Modifiers },
    /// A key pressed wherever the keyboard is: the browser takes its
    /// shortcuts, before the page or the field sees them.
    Shortcut { key: Key, modifiers: Modifiers },
    /// A key pressed in the bar, which the input method did not take.
    Key { key: Key, modifiers: Modifiers },
    /// Text typed, as the input method gives it.
    Text(String),
    /// What the input method is composing, not yet typed; empty once done.
    Preedit(String),
    /// The clipboard's text, asked for by [`Effect::Paste`].
    Pasted(String),
    /// The keyboard went from the bar to the page.
    Blurred,
    /// A tab's page said something about itself.
    Page { tab: TabId, news: News },
    /// The window was maximized, or no longer is.
    Maximized(bool),
    /// The desktop's layout of the window's buttons.
    WindowButtons(WindowButtons),
}

/// What a page says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Title(String),
    Address(String),
    Loading(bool),
    History { back: bool, forward: bool },
}

/// Which way a page goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Forward,
    Reload,
    Stop,
}

/// What the platform's window must do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// A page made for a new tab, loading `uri`.
    Open {
        tab: TabId,
        uri: String,
    },
    Load {
        tab: TabId,
        uri: String,
    },
    /// The tab's page put in front of the others.
    Show(TabId),
    /// The tab's page closed for good.
    Close(TabId),
    Go {
        tab: TabId,
        way: Way,
    },
    /// The keyboard given to the bar: what is typed goes to the field.
    FocusBar,
    /// The keyboard given to the tab's page.
    FocusPage(TabId),
    /// Text put on the clipboard.
    Copy(String),
    /// The clipboard's text asked for; it comes back as [`Event::Pasted`].
    Paste,
    /// What a window button does: minimize, maximize or restore, close.
    Window(WindowButton),
    /// The mouse pointer's look over the bar.
    Cursor(Cursor),
}

/// What an event came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub effects: Vec<Effect>,
    /// Whether the browser took the event: a key it did not take goes on
    /// to the page; a press it did not take, on the strip, drags the window.
    pub handled: bool,
}

/// A press on the bar, until it is released.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    /// A control pressed, which acts when released over it.
    Control(crate::chrome::Control),
    /// A tab held, moved along the strip once dragged far enough.
    Tab { tab: TabId, from: f32, dragging: bool },
    /// The field's text being selected by dragging across it.
    Selecting,
}

/// A browser window: its tabs, its bar, and what the keyboard is in.
pub struct Window {
    tabs: Tabs,
    chrome: Chrome,
    fonts: Fonts,
    /// What is typed in the address field, while it has the keyboard.
    editing: Option<Field>,
    /// What the input method is composing in the field.
    composing: String,
    press: Option<Press>,
    cursor: Cursor,
    maximized: bool,
    redraw: bool,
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
        let mut tabs = Tabs::new(uris.first().map_or(BLANK, String::as_str));
        for uri in uris.iter().skip(1) {
            tabs.open(uri);
        }
        tabs.select_place(0);
        let mut window = Self {
            tabs,
            chrome: Chrome::new()?,
            fonts: Fonts::new(),
            editing: None,
            composing: String::new(),
            press: None,
            cursor: Cursor::Default,
            maximized: false,
            redraw: true,
            exists,
        };
        window.refresh();
        Ok(window)
    }

    /// What the platform's window does first: each tab's page made, the
    /// first shown and given the keyboard — or, when it is blank, the field.
    pub fn start(&mut self) -> Vec<Effect> {
        let opened = self.tabs.all().iter();
        let mut effects: Vec<Effect> =
            opened.map(|tab| Effect::Open { tab: tab.id, uri: tab.address.clone() }).collect();
        let front = self.tabs.current().clone();
        effects.push(Effect::Show(front.id));
        if front.address == BLANK {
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
        let moving = matches!(event, Event::Pointer { action: Pointer::Move, .. });
        let outcome = match event {
            Event::Pointer { action, at, modifiers } => self.pointer(action, at, modifiers),
            Event::Shortcut { key, modifiers } => self.shortcut(key, modifiers),
            Event::Key { key, modifiers } => self.key(key, modifiers),
            Event::Text(text) | Event::Pasted(text) => self.type_text(&text),
            Event::Preedit(text) => self.compose(text),
            Event::Blurred => {
                self.editing = None;
                Outcome::default()
            }
            Event::Page { tab, news } => {
                self.page_said(tab, news);
                Outcome::default()
            }
            Event::Maximized(maximized) => {
                self.maximized = maximized;
                Outcome::default()
            }
            Event::WindowButtons(buttons) => {
                self.chrome.show_window_buttons(&buttons);
                Outcome::default()
            }
        };
        if !moving {
            self.refresh();
        }
        outcome
    }

    /// The bar drawn over the whole of `canvas`.
    pub fn draw(&mut self, canvas: &mut Canvas, dark: bool) {
        self.chrome.draw(canvas, &mut self.fonts, dark);
    }

    /// Whether the bar has changed since it was last asked: the platform's
    /// window draws it again when it has.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    /// The tabs, in the order shown.
    #[must_use]
    pub fn tabs(&self) -> &Tabs {
        &self.tabs
    }

    /// What is being typed in the address field, while it has the keyboard.
    #[must_use]
    pub fn editing(&self) -> Option<&Field> {
        self.editing.as_ref()
    }

    /// Where the field's caret is on the bar, by its last drawing: what an
    /// input method puts its choices beside.
    #[must_use]
    pub fn caret_area(&self) -> Option<render::Rect> {
        self.chrome.caret_area()
    }

    /// The bar's text, an element a line: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.chrome.outline()
    }

    fn page_said(&mut self, id: TabId, news: News) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        match news {
            News::Title(title) => tab.title = title,
            News::Address(address) => tab.address = address,
            News::Loading(loading) => tab.loading = loading,
            News::History { back, forward } => (tab.can_back, tab.can_forward) = (back, forward),
        }
    }

    /// The field given the keyboard, holding the page's address all
    /// selected, so that typing replaces it.
    fn edit_address(&mut self) -> Vec<Effect> {
        let mut field = Field::default();
        field.set(address::shown(&self.tabs.current().address));
        field.select_all();
        self.editing = Some(field);
        vec![Effect::FocusBar]
    }

    /// The tab `id` put in front, the field given up.
    fn show_tab(&mut self, id: TabId) -> Vec<Effect> {
        self.tabs.select(id);
        self.editing = None;
        vec![Effect::Show(id), Effect::FocusPage(id)]
    }

    /// A blank tab opened after the one in front, its field ready.
    fn new_tab(&mut self) -> Vec<Effect> {
        let tab = self.tabs.open(BLANK);
        let mut effects = vec![Effect::Open { tab, uri: BLANK.to_owned() }, Effect::Show(tab)];
        effects.extend(self.edit_address());
        effects
    }

    /// The tab `id` closed; the window closed with its last tab.
    fn close_tab(&mut self, id: TabId) -> Vec<Effect> {
        let was_front = self.tabs.current().id == id;
        match self.tabs.close(id) {
            Some(front) if was_front => {
                self.editing = None;
                vec![Effect::Close(id), Effect::Show(front), Effect::FocusPage(front)]
            }
            Some(_) => vec![Effect::Close(id)],
            None => vec![Effect::Window(WindowButton::Close)],
        }
    }

    /// The page in front sent `way`, if it can go there.
    fn go(&self, way: Way) -> Vec<Effect> {
        let tab = self.tabs.current();
        let can = match way {
            Way::Back => tab.can_back,
            Way::Forward => tab.can_forward,
            Way::Reload | Way::Stop => true,
        };
        if can { vec![Effect::Go { tab: tab.id, way }] } else { Vec::new() }
    }

    /// The bar made to show the window as it is now.
    fn refresh(&mut self) {
        let current = self.tabs.current().clone();
        let shown = self.chrome.show_tabs(self.tabs.all(), current.id).and_then(|()| {
            self.chrome.show_navigation(current.can_back, current.can_forward, current.loading)
        });
        if self.editing.is_none() {
            self.composing.clear();
        }
        let view = match &self.editing {
            Some(field) => AddressView::Editing(field, &self.composing),
            None => AddressView::Page(&current.address),
        };
        if let Err(error) = shown.and_then(|()| self.chrome.show_address(view)) {
            // A page's title or address too long for the bar: the page
            // goes on, the bar shows what it had.
            eprintln!("bek-browser: {error}");
        }
        self.redraw = true;
    }
}

#[cfg(test)]
mod tests;
