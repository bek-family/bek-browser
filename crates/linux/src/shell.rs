//! The window's GTK half: the core's effects carried out on the widgets,
//! and what the widgets report handed to the core. It decides nothing
//! itself.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use browser::input::Cursor;
use browser::tabs::TabId;
use browser::window_buttons::WindowButton;
use browser::{Effect, Event, Way, Window};
use gtk::gio;
use gtk::prelude::*;
use webkit::prelude::*;

use crate::{pages, shot};

/// The core window and the widgets that show it.
pub struct Shell {
    pub core: RefCell<Window>,
    pub window: gtk::ApplicationWindow,
    /// The bar: the strip of tabs and the toolbar, which Bek's engine draws.
    pub bar: gtk::DrawingArea,
    /// The pages, one shown at a time; the others live on behind it.
    pub stack: gtk::Stack,
    pub pages: RefCell<HashMap<TabId, webkit::WebView>>,
    /// The input method the field is typed through.
    pub method: gtk::IMMulticontext,
    pub dark: Cell<bool>,
    /// The shot to take once the pages have loaded, for `--shot`.
    pub shot: Option<Rc<shot::Shot>>,
}

impl Shell {
    /// `event` handed to the core and its effects carried out: whether the
    /// core took it.
    pub fn send(self: &Rc<Self>, event: Event) -> bool {
        let outcome = self.core.borrow_mut().handle(event);
        for effect in outcome.effects {
            self.carry_out(effect);
        }
        self.redraw();
        outcome.handled
    }

    /// The effects the core starts with carried out.
    pub fn start(self: &Rc<Self>) {
        let effects = self.core.borrow_mut().start();
        for effect in effects {
            self.carry_out(effect);
        }
        self.redraw();
    }

    /// The tab's page; the map is not held while the caller uses it, so
    /// that what GTK does with the page may come back here.
    pub fn page(&self, tab: TabId) -> Option<webkit::WebView> {
        self.pages.borrow().get(&tab).cloned()
    }

    fn redraw(&self) {
        if self.core.borrow_mut().take_redraw() {
            self.bar.queue_draw();
        }
    }

    fn carry_out(self: &Rc<Self>, effect: Effect) {
        match effect {
            Effect::Open { tab, uri } => pages::open(self, tab, &uri),
            Effect::Load { tab, uri } => self.with_page(tab, |page| page.load_uri(&uri)),
            Effect::Show(tab) => self.with_page(tab, |page| self.stack.set_visible_child(page)),
            Effect::Close(tab) => {
                let page = self.pages.borrow_mut().remove(&tab);
                if let Some(page) = page {
                    self.stack.remove(&page);
                }
            }
            Effect::Go { tab, way } => self.with_page(tab, |page| go(page, way)),
            Effect::FocusBar => {
                self.bar.grab_focus();
            }
            Effect::FocusPage(tab) => self.with_page(tab, |page| {
                page.grab_focus();
            }),
            Effect::Copy(text) => self.bar.clipboard().set_text(&text),
            Effect::Paste => self.paste(),
            Effect::Window(button) => self.window_button(button),
            Effect::Cursor(cursor) => self.bar.set_cursor_from_name(Some(cursor_name(cursor))),
        }
    }

    fn with_page(&self, tab: TabId, act: impl FnOnce(&webkit::WebView)) {
        if let Some(page) = self.page(tab) {
            act(&page);
        }
    }

    /// The clipboard's text read, and handed to the core when it comes.
    fn paste(self: &Rc<Self>) {
        let shell = Rc::downgrade(self);
        self.bar.clipboard().read_text_async(None::<&gio::Cancellable>, move |text| {
            if let (Some(shell), Ok(Some(text))) = (shell.upgrade(), text) {
                shell.send(Event::Pasted(text.into()));
            }
        });
    }

    fn window_button(&self, button: WindowButton) {
        match button {
            WindowButton::Minimize => self.window.minimize(),
            WindowButton::Maximize if self.window.is_maximized() => self.window.unmaximize(),
            WindowButton::Maximize => self.window.maximize(),
            WindowButton::Close => self.window.close(),
        }
    }
}

fn go(page: &webkit::WebView, way: Way) {
    match way {
        Way::Back => page.go_back(),
        Way::Forward => page.go_forward(),
        Way::Reload => page.reload(),
        Way::Stop => page.stop_loading(),
    }
}

/// The pointer's look, by its name in the cursor theme.
fn cursor_name(cursor: Cursor) -> &'static str {
    match cursor {
        Cursor::Default => "default",
        Cursor::Pointer => "pointer",
        Cursor::Text => "text",
    }
}
