//! Bek Store's app: its pages, as an app store's are on a phone and on a
//! computer. The device reads the repository, installs and keeps
//! everything; the app shows what it tells (`store`) and asks it for what
//! a person wants.
//!
//! [`shop`] is the store as the device last told of it, [`pictures`] the
//! repository's pictures, [`words`] what is said of an app, and [`view`]
//! the pages.

mod pictures;
mod shop;
mod view;
mod words;

use bek_sdk::bek::host::host_api;
use bek_sdk::bek::phone::store;
use bek_sdk::ui::{App, Node, Swipe};

use crate::shop::{Category, Shop};

/// How long a banner is shown before the next one, in ms.
const BANNER: i64 = 8000;
/// How long the places of what loads are bright, and then dim, in ms.
const GLOW: i64 = 550;

/// The store's pages, one of which is open under the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Home,
    /// The apps of a kind, or all.
    Apps(Option<Category>),
    Library,
}

/// Whether the repository was read since the app began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Coming {
    /// Not yet: the places of what will be there are shown, dim every
    /// other time.
    First { dim: bool },
    /// Read, or it could not be.
    Come,
}

/// What a person's acts say to the app.
#[derive(Clone)]
enum Msg {
    Tab(Tab),
    /// An app's page opened, over what is open.
    Open(String),
    Back,
    Typed(String),
    /// The banner that many after this one.
    Turn(i8),
    /// The app's screenshot of that number shown whole; none, shut.
    Shot(Option<usize>),
    /// All of what an app says of itself, or its beginning.
    Whole(bool),
    Install(String),
    UpdateAll,
    Launch(String),
    AddToHome(String),
    /// Whether to remove the app is asked, or no longer.
    Ask(bool),
    Remove(String),
    Allow(String, String, bool),
    Browse(String),
    Refresh,
}

/// The app's state.
struct StoreApp {
    shop: Shop,
    tab: Tab,
    /// The apps' pages open, one over another.
    opened: Vec<String>,
    typed: String,
    banner: usize,
    /// When the banner, or the places' light, was turned last, in ms since
    /// 1970.
    turned: i64,
    coming: Coming,
    shot: Option<usize>,
    whole: bool,
    asking: bool,
}

impl Default for StoreApp {
    fn default() -> Self {
        Self {
            shop: Shop::read(),
            tab: Tab::Home,
            opened: Vec::new(),
            typed: String::new(),
            banner: 0,
            turned: host_api::now_millis(),
            coming: Coming::First { dim: false },
            shot: None,
            whole: false,
            asking: false,
        }
    }
}

impl App for StoreApp {
    type Msg = Msg;

    fn view(&self) -> Node<Msg> {
        view::page(self)
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Tab(tab) => self.go(tab),
            Msg::Open(name) => self.opened(|opened| opened.push(name)),
            Msg::Back => self.leave(),
            Msg::Typed(text) => {
                self.opened(Vec::clear);
                self.typed = text;
            }
            Msg::Turn(by) => self.turn(by),
            Msg::Shot(shot) => self.shot = shot,
            Msg::Whole(whole) => self.whole = whole,
            Msg::Ask(asking) => self.asking = asking,
            Msg::Remove(name) => {
                self.asking = false;
                store::uninstall(&name);
            }
            Msg::Install(name) => store::install(&name),
            Msg::UpdateAll => {
                self.shop.old().iter().for_each(|app| store::install(&app.listing.name));
            }
            Msg::Launch(name) => store::open(&name),
            Msg::AddToHome(name) => store::add_to_home(&name),
            Msg::Allow(name, need, on) => store::allow(&name, &need, on),
            Msg::Browse(address) => store::browse(&address),
            Msg::Refresh => store::refresh(),
        }
        self.wait();
    }

    fn back(&self) -> Option<Msg> {
        let home = self.tab == Tab::Home && self.opened.is_empty() && self.typed.is_empty();
        (!home).then_some(Msg::Back)
    }

    /// The store read again as the device tells of it, the banner turned
    /// when its time came: whether the page changed.
    fn refresh(&mut self) -> bool {
        let shop = Shop::read();
        let mut changed = shop != self.shop || pictures::came();
        if shop.failure.is_some() || (self.shop.reading && !shop.reading) {
            self.coming = Coming::Come;
        }
        self.shop = shop;
        if self.due().is_some_and(|due| host_api::now_millis() >= due) {
            if self.is_loading() {
                self.coming = Coming::First { dim: !self.is_dim() };
                self.turned = host_api::now_millis();
            } else {
                self.turn(1);
            }
            changed = true;
        }
        self.wait();
        changed
    }
}

impl StoreApp {
    /// The app whose page is open over the rest.
    fn open(&self) -> Option<&shop::App> {
        self.opened.last().and_then(|name| self.shop.find(name))
    }

    fn go(&mut self, tab: Tab) {
        self.opened(Vec::clear);
        self.typed.clear();
        self.tab = tab;
    }

    /// The pages open changed by `change`, the one over the rest shown
    /// from its beginning.
    fn opened(&mut self, change: impl FnOnce(&mut Vec<String>)) {
        change(&mut self.opened);
        (self.shot, self.whole, self.asking) = (None, false, false);
    }

    /// What is over the rest left: the screenshot, the question, the app's
    /// page, the search, and then the tab for the first.
    fn leave(&mut self) {
        if self.shot.take().is_some() || std::mem::take(&mut self.asking) {
            return;
        }
        if !self.opened.is_empty() {
            self.opened(|opened| _ = opened.pop());
        } else if self.typed.is_empty() {
            self.tab = Tab::Home;
        } else {
            self.typed.clear();
        }
    }

    /// The banner `by` after the one shown, or before it.
    fn turn(&mut self, by: i8) {
        let count = self.shop.banners.len().max(1);
        let step = usize::from(by.unsigned_abs()) % count;
        let step = if by < 0 { count - step } else { step };
        self.banner = (self.banner + step) % count;
        self.turned = host_api::now_millis();
    }

    /// Whether the repository is still to come, nothing of it known: the
    /// apps installed, which are known before it, are not shown for it.
    fn is_loading(&self) -> bool {
        !self.shop.is_known() && (self.shop.reading || self.coming != Coming::Come)
    }

    fn is_dim(&self) -> bool {
        self.coming == Coming::First { dim: true }
    }

    /// When what shows changes by itself: the light of the places of what
    /// loads, or the banner, while it is seen.
    fn due(&self) -> Option<i64> {
        if self.is_loading() {
            return Some(self.turned + GLOW);
        }
        let turning = self.back().is_none() && self.shop.banners.len() > 1;
        turning.then_some(self.turned + BANNER)
    }

    /// Another run asked for when that time comes.
    fn wait(&self) {
        if let Some(due) = self.due() {
            let left = (due - host_api::now_millis()).clamp(16, BANNER);
            host_api::request_frame(u32::try_from(left).unwrap_or_default());
        }
    }
}

/// How far a swipe turns what is shown one at a time.
fn turned(way: Swipe) -> i8 {
    if way == Swipe::Left { 1 } else { -1 }
}

bek_sdk::run!(StoreApp);
