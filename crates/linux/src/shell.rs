//! The window's GTK half: the core's effects carried out on the widgets,
//! and what the widgets report handed to the core. It decides nothing
//! itself.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Instant;

use browser::input::Cursor;
use browser::tabs::TabId;
use browser::window_buttons::WindowButton;
use browser::{Effect, Event, Way, Window};
use desk::{copying, media, picker, program};
use gtk::prelude::*;
use gtk::{gio, glib};
use webkit::prelude::*;

use crate::questions::Question;
use crate::{apps, pages, popup, questions, settings, shot};

/// The core window and the widgets that show it.
pub struct Shell {
    pub core: RefCell<Window>,
    /// Its number among the windows, which its apps' songs and videos are
    /// owned by.
    pub key: u64,
    pub window: gtk::ApplicationWindow,
    /// The bar: the strip of tabs and the toolbar, which Bek's engine draws.
    pub bar: gtk::DrawingArea,
    /// The pages, one shown at a time; the others live on behind it.
    pub stack: gtk::Stack,
    pub pages: RefCell<HashMap<TabId, webkit::WebView>>,
    /// The surfaces of the tabs that show apps.
    pub apps: RefCell<HashMap<TabId, gtk::DrawingArea>>,
    /// The timer for the frame the app in front asked for.
    pub timer: RefCell<Option<glib::SourceId>>,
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
    /// A private window's own network session, which keeps nothing: its
    /// pages' cookies, storage and cache gone with it.
    pub session: Option<webkit::NetworkSession>,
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

    /// What shows `tab`: its web page, or its app's surface.
    pub fn widget(&self, tab: TabId) -> Option<gtk::Widget> {
        let page = self.page(tab).map(Cast::upcast);
        page.or_else(|| self.apps.borrow().get(&tab).map(|area| area.clone().upcast()))
    }

    /// Its tabs' pages.
    pub fn all_pages(&self) -> Vec<webkit::WebView> {
        self.pages.borrow().values().cloned().collect()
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
    fn follow(self: &Rc<Self>) {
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
        if let Some(tab) = core.take_app_redraw()
            && let Some(area) = self.apps.borrow().get(&tab)
        {
            area.queue_draw();
        }
        let wake = core.next_wake();
        drop(core);
        self.wake_at(wake);
    }

    /// A tick sent to the core at `wake`, the frame the app in front asked
    /// for; the one asked before given up.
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
                    shell.send(Event::Tick);
                }
            },
        );
        self.timer.replace(Some(timer));
    }

    fn carry_out(self: &Rc<Self>, effect: Effect) {
        match effect {
            Effect::Open { tab, uri } => pages::open(self, tab, &uri),
            Effect::OpenApp(tab) => apps::open(self, tab),
            Effect::Adopt(tab) => pages::adopt(self, tab),
            Effect::Load { tab, uri } => self.with_page(tab, |page| page.load_uri(&uri)),
            Effect::Show(tab) => {
                if let Some(widget) = self.widget(tab) {
                    self.stack.set_visible_child(&widget);
                }
            }
            Effect::Close(tab) => {
                let page = self.pages.borrow_mut().remove(&tab).map(Cast::upcast::<gtk::Widget>);
                let app = self.apps.borrow_mut().remove(&tab).map(Cast::upcast);
                for widget in [page, app].into_iter().flatten() {
                    self.stack.remove(&widget);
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
            Effect::FocusPage(tab) => {
                if let Some(widget) = self.widget(tab) {
                    widget.grab_focus();
                }
            }
            Effect::Copy(text) => copying::copy(&self.bar, &text, false),
            Effect::CopySecret(text) => copying::copy(&self.bar, &text, true),
            Effect::Paste => self.paste(),
            Effect::Answer { id, allow } => questions::answer(self, id, allow),
            Effect::OpenPopup { anchor, size, grabs } => popup::open(self, anchor, size, grabs),
            Effect::ClosePopup => self.popover.popdown(),
            Effect::OpenFile(path) => self.launch(&path, false),
            Effect::ShowFile(path) => self.launch(&path, true),
            Effect::NewWindow { private } => {
                if let Some(application) = self.window.application() {
                    let action = if private { "new-private-window" } else { "new-window" };
                    application.activate_action(action, None);
                }
            }
            Effect::Shared => {
                settings::apply(&self.core.borrow().settings());
                // Each window shows it once this one is done.
                glib::idle_add_local_once(tick_all);
            }
            Effect::ClearSiteData => settings::clear_site_data(),
            Effect::MakeDefault => make_default(),
            Effect::Window(button) => self.window_button(button),
            Effect::LaunchApp(target) => program::launch(&["--app", &target]),
            Effect::Pick { tab, ask } => self.pick(tab, ask),
            Effect::Cursor(cursor) => self.bar.set_cursor_from_name(Some(cursor_name(cursor))),
            other => self.carry_out_media(other),
        }
    }

    /// What an app asked of the sound and of its video, played.
    fn carry_out_media(self: &Rc<Self>, effect: Effect) {
        match effect {
            Effect::Audio { tab, ask } => media::audio((self.key, tab.0), ask),
            Effect::Video { tab, ask } => {
                let told = Rc::downgrade(self);
                let seen = move |seen| {
                    let Some(shell) = told.upgrade() else {
                        return;
                    };
                    shell.send(match seen {
                        media::Seen::Frame { width, height, rgba } => {
                            Event::VideoFrame { tab, width, height, rgba }
                        }
                        media::Seen::Ended => Event::VideoEnded(tab),
                    });
                };
                media::video((self.key, tab.0), ask, Rc::new(seen));
            }
            _ => {}
        }
    }

    /// Told what plays, as long as it is open.
    pub fn hear(self: &Rc<Self>) {
        let told = Rc::downgrade(self);
        media::listen(Box::new(move |view| {
            let Some(shell) = told.upgrade() else {
                return false;
            };
            shell.send(Event::Audio(view.clone()));
            true
        }));
    }

    /// The desktop's file dialog shown for the app in `tab`, what became
    /// of it handed to the core.
    fn pick(self: &Rc<Self>, tab: TabId, ask: browser::apps::PickAsk) {
        let told = Rc::downgrade(self);
        let done = move |id, picked| {
            if let Some(shell) = told.upgrade() {
                shell.send(Event::Picked { tab, id, picked });
            }
        };
        picker::show(self.window.upcast_ref(), ask, Box::new(done));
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
        let done = |result: Result<(), glib::Error>| {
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

/// The browser made the desktop's default, and each window told whether
/// it is now.
fn make_default() {
    settings::make_default();
    let default = settings::default_browser();
    glib::idle_add_local_once(move || {
        for shell in all() {
            shell.send(Event::DefaultBrowser(default));
        }
    });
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

thread_local! {
    /// The shells of the windows open: what a waker from another thread
    /// ticks, on the thread GTK runs on.
    static SHELLS: RefCell<Vec<Weak<Shell>>> = const { RefCell::new(Vec::new()) };
}

/// `shell` woken with the others when an app's work on another thread is
/// done.
pub fn register(shell: &Rc<Shell>) {
    SHELLS.with_borrow_mut(|shells| {
        shells.retain(|kept| kept.strong_count() > 0);
        shells.push(Rc::downgrade(shell));
    });
}

/// The shells of the windows open.
pub fn all() -> Vec<Rc<Shell>> {
    SHELLS.with_borrow(|shells| shells.iter().filter_map(Weak::upgrade).collect())
}

/// A tick sent to each window.
fn tick_all() {
    for shell in all() {
        shell.send(Event::Tick);
    }
}

/// What wakes the windows from another thread: a tick sent to each, on
/// GTK's thread.
pub fn waker() -> browser::apps::Waker {
    // Not at idle's priority: an app that plays a video keeps the window
    // busy, and idle would never come.
    Arc::new(|| {
        glib::MainContext::default().invoke_with_priority(glib::Priority::DEFAULT, tick_all);
    })
}
