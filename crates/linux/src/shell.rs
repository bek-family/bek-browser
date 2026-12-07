//! The window's GTK half: the core's effects carried out on the widgets,
//! and what the widgets report handed to the core. It decides nothing
//! itself.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use browser::input::Cursor;
use browser::tabs::TabId;
use browser::window_buttons::WindowButton;
use browser::{Effect, Event, Way, Window};
use gtk::gio;
use gtk::prelude::*;
use webkit::prelude::*;

use crate::questions::Question;
use crate::{pages, popup, questions, shot};

/// The core window and the widgets that show it.
pub struct Shell {
    pub core: RefCell<Window>,
    pub window: gtk::ApplicationWindow,
    /// The bar: the strip of tabs and the toolbar, which Bek's engine draws.
    pub bar: gtk::DrawingArea,
    /// The pages, one shown at a time; the others live on behind it.
    pub stack: gtk::Stack,
    pub pages: RefCell<HashMap<TabId, webkit::WebView>>,
    /// A page WebKit made for a page's new window, until the core says
    /// which tab it is ([`Effect::Adopt`]).
    pub adopting: RefCell<Option<webkit::WebView>>,
    /// The popup the bar opens (the menu, the downloads), and what it draws on.
    pub popover: gtk::Popover,
    pub popup: gtk::DrawingArea,
    /// The questions sites asked, by the number the core knows them by.
    pub questions: RefCell<HashMap<u64, Question>>,
    pub downloads: RefCell<HashMap<u64, webkit::Download>>,
    /// The next number for a question or a download.
    pub next: Cell<u64>,
    /// The input method the bar's fields are typed through.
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
        self.follow();
        outcome.handled
    }

    /// The effects the core starts with carried out.
    pub fn start(self: &Rc<Self>) {
        let effects = self.core.borrow_mut().start();
        for effect in effects {
            self.carry_out(effect);
        }
        self.follow();
    }

    /// The tab's page; the map is not held while the caller uses it, so
    /// that what GTK does with the page may come back here.
    pub fn page(&self, tab: TabId) -> Option<webkit::WebView> {
        self.pages.borrow().get(&tab).cloned()
    }

    /// The tab whose page `page` is.
    pub fn tab_of(&self, page: &webkit::WebView) -> Option<TabId> {
        self.pages.borrow().iter().find(|(_, shown)| *shown == page).map(|(tab, _)| *tab)
    }

    /// A number for a question or a download, never given before.
    pub fn number(&self) -> u64 {
        let number = self.next.get() + 1;
        self.next.set(number);
        number
    }

    /// The widgets made to follow the core: the bar as tall as it is and
    /// drawn again when it changed, the popup as large as its page.
    fn follow(&self) {
        let mut core = self.core.borrow_mut();
        let height = core.bar_height().ceil() as i32;
        if self.bar.content_height() != height {
            self.bar.set_content_height(height);
        }
        if core.take_redraw() {
            self.bar.queue_draw();
        }
        if self.popover.is_visible()
            && let Some((width, height)) = core.popup_size()
        {
            popup::resize(&self.popup, (width, height));
        }
        if core.take_popup_redraw() {
            self.popup.queue_draw();
        }
    }

    fn carry_out(self: &Rc<Self>, effect: Effect) {
        match effect {
            Effect::Open { tab, uri } => pages::open(self, tab, &uri),
            Effect::Adopt(tab) => pages::adopt(self, tab),
            Effect::Load { tab, uri } => self.with_page(tab, |page| page.load_uri(&uri)),
            Effect::Show(tab) => self.with_page(tab, |page| self.stack.set_visible_child(page)),
            Effect::Close(tab) => {
                let page = self.pages.borrow_mut().remove(&tab);
                if let Some(page) = page {
                    self.stack.remove(&page);
                }
            }
            Effect::Go { tab, way } => self.with_page(tab, |page| go(page, way)),
            Effect::Zoom { tab, percent } => {
                self.with_page(tab, |page| page.set_zoom_level(f64::from(percent) / 100.0));
            }
            Effect::Find { .. }
            | Effect::FindNext(_)
            | Effect::FindPrevious(_)
            | Effect::FindDone(_) => pages::find(self, &effect),
            Effect::Print(tab) => self.with_page(tab, |page| {
                webkit::PrintOperation::new(page).run_dialog(Some(&self.window));
            }),
            Effect::Inspect(tab) => self.with_page(tab, pages::inspect),
            other => self.carry_out_more(other),
        }
    }

    fn carry_out_more(self: &Rc<Self>, effect: Effect) {
        match effect {
            Effect::FocusBar => {
                self.bar.grab_focus();
            }
            Effect::FocusPage(tab) => self.with_page(tab, |page| {
                page.grab_focus();
            }),
            Effect::Copy(text) => self.bar.clipboard().set_text(&text),
            Effect::Paste => self.paste(),
            Effect::Answer { id, allow } => questions::answer(self, id, allow),
            Effect::OpenPopup { anchor, size } => popup::open(self, anchor, size),
            Effect::ClosePopup => self.popover.popdown(),
            Effect::OpenFile(path) => self.launch(&path, false),
            Effect::ShowFile(path) => self.launch(&path, true),
            Effect::NewWindow => {
                if let Some(application) = self.window.application() {
                    application.activate_action("new-window", None);
                }
            }
            Effect::Window(button) => self.window_button(button),
            Effect::Cursor(cursor) => self.bar.set_cursor_from_name(Some(cursor_name(cursor))),
            _ => {}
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

    /// A file opened with what the desktop opens it with, or shown in its
    /// folder.
    fn launch(&self, path: &Path, folder: bool) {
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
        let done = |result: Result<(), gtk::glib::Error>| {
            if let Err(error) = result {
                eprintln!("bek-browser: {error}");
            }
        };
        if folder {
            launcher.open_containing_folder(Some(&self.window), None::<&gio::Cancellable>, done);
        } else {
            launcher.launch(Some(&self.window), None::<&gio::Cancellable>, done);
        }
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
