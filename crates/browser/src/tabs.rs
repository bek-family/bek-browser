//! The window's tabs: their order, which is in front, and what each page
//! has said about itself — its title, its address, whether it is loading
//! and whether it can go back or forward.

use crate::address;

/// A tab, by a number it keeps for its life whatever its place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// The zoom a page starts at, in percent.
pub const NORMAL_ZOOM: u16 = 100;

/// A picture as the platform's window hands it over: straight RGBA, a row
/// after another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Which ways a page can go through what it has shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub back: bool,
    pub forward: bool,
}

/// What a tab's page has said about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub title: String,
    pub address: String,
    pub loading: bool,
    /// How far it has loaded, in percent, while it loads.
    pub progress: u8,
    pub history: History,
    /// The site's icon, and a number that changes each time it does.
    pub icon: Option<Picture>,
    pub icon_serial: u64,
    /// How large the page is drawn, in percent.
    pub zoom: u16,
    /// Whether its connection's certificate is trusted; false once one
    /// was opened anyway.
    pub trusted: bool,
    /// The Bek app the page says is its own (`<link rel="bek-app">`).
    pub app_link: Option<String>,
    /// Whether it shows the browser's page saying why its address could
    /// not be opened (or is not trusted): a page not kept in the history,
    /// until it goes elsewhere or is loaded again.
    pub failed: bool,
    /// The addresses it showed before the page it shows, and after it
    /// (once Back went to them), that its page cannot go back or forward
    /// to itself: the start page, an app, a site left for an app; the
    /// nearest last.
    pub earlier: Vec<String>,
    pub later: Vec<String>,
}

impl Tab {
    fn new(id: TabId, address: &str) -> Self {
        Self {
            id,
            title: String::new(),
            address: address.to_owned(),
            loading: false,
            progress: 0,
            history: History::default(),
            icon: None,
            icon_serial: 0,
            zoom: NORMAL_ZOOM,
            trusted: true,
            app_link: None,
            failed: false,
            earlier: Vec::new(),
            later: Vec::new(),
        }
    }

    /// What its page said of itself forgotten — its title, its icon, its
    /// history, its loading — for a page of another kind, which says its
    /// own.
    pub fn forget_what_the_page_said(&mut self) {
        let shown = Self::new(self.id, &self.address);
        self.title = shown.title;
        self.loading = shown.loading;
        self.progress = shown.progress;
        self.history = shown.history;
        self.icon = None;
        self.icon_serial += 1;
        self.trusted = shown.trusted;
        self.app_link = None;
        self.failed = false;
    }

    /// The tab made to show the app at `address` in place of its page:
    /// what the page said of itself forgotten, the page kept to go back to.
    pub fn shows_app(&mut self, address: &str) {
        let (zoom, icon_serial) = (self.zoom, self.icon_serial + 1);
        let (mut earlier, later) = (std::mem::take(&mut self.earlier), Vec::new());
        if self.address != address::BLANK && self.address != address {
            earlier.push(std::mem::take(&mut self.address));
        }
        *self = Self { icon_serial, zoom, earlier, later, ..Self::new(self.id, address) };
    }

    /// What its tab says: its title, else its address while it has none;
    /// `None` for a blank page, which the bar calls a new tab.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        if !self.title.is_empty() {
            Some(&self.title)
        } else if !address::shown(&self.address).is_empty() {
            Some(&self.address)
        } else {
            None
        }
    }
}

/// The tabs, in the order they are shown, and the one in front. There is
/// always at least one: closing the last ends the window instead.
#[derive(Debug)]
pub struct Tabs {
    list: Vec<Tab>,
    current: usize,
    next: u64,
}

impl Tabs {
    /// One tab, showing `address`.
    #[must_use]
    pub fn new(address: &str) -> Self {
        Self { list: vec![Tab::new(TabId(1), address)], current: 0, next: 2 }
    }

    /// A new tab showing `address`, just after the one in front, and put in
    /// front.
    pub fn open(&mut self, address: &str) -> TabId {
        self.open_after(self.current().id, address, true)
    }

    /// A new tab showing `address`, just after the tab `after` (a page's
    /// link opened in a tab of its own), put in front when `front`.
    pub fn open_after(&mut self, after: TabId, address: &str, front: bool) -> TabId {
        let id = TabId(self.next);
        self.next += 1;
        let place = self.place(after).map_or(self.list.len(), |place| place + 1);
        self.list.insert(place, Tab::new(id, address));
        if front {
            self.current = place;
        } else if place <= self.current {
            self.current += 1;
        }
        id
    }

    /// The tab `id` closed; the one put in front instead, or `None` when it
    /// was the last (the window then ends). A tab closed in front gives
    /// way to the one after it, else the one before.
    pub fn close(&mut self, id: TabId) -> Option<TabId> {
        let place = self.place(id)?;
        if self.list.len() == 1 {
            return None;
        }
        self.list.remove(place);
        if place < self.current || self.current == self.list.len() {
            self.current -= 1;
        }
        Some(self.current().id)
    }

    /// The tab `id` put in front: whether there is one.
    pub fn select(&mut self, id: TabId) -> bool {
        self.place(id).map(|place| self.current = place).is_some()
    }

    /// The tab at `place` (0 the first) put in front; the last for one
    /// past them all.
    pub fn select_place(&mut self, place: usize) -> TabId {
        self.current = place.min(self.list.len() - 1);
        self.current().id
    }

    /// The tab `by` places along from the one in front put in front,
    /// going round past either end.
    pub fn step(&mut self, by: isize) -> TabId {
        let count = self.list.len() as isize;
        self.current = (self.current as isize + by).rem_euclid(count) as usize;
        self.current().id
    }

    /// The tab `id` moved to `place`, the others closing up around it.
    pub fn move_to(&mut self, id: TabId, place: usize) {
        let Some(from) = self.place(id) else {
            return;
        };
        let front = self.current().id;
        let tab = self.list.remove(from);
        self.list.insert(place.min(self.list.len()), tab);
        if let Some(front) = self.place(front) {
            self.current = front;
        }
    }

    /// The tab in front.
    #[must_use]
    pub fn current(&self) -> &Tab {
        &self.list[self.current]
    }

    /// The tab `id`, to write what its page said.
    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.list.iter_mut().find(|tab| tab.id == id)
    }

    /// The tabs in the order shown.
    #[must_use]
    pub fn all(&self) -> &[Tab] {
        &self.list
    }

    /// Where the tab `id` is shown, 0 the first.
    #[must_use]
    pub fn place(&self, id: TabId) -> Option<usize> {
        self.list.iter().position(|tab| tab.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(tabs: &Tabs) -> Vec<u64> {
        tabs.all().iter().map(|tab| tab.id.0).collect()
    }

    #[test]
    fn a_new_tab_opens_after_the_one_in_front_and_comes_to_the_front() {
        let mut tabs = Tabs::new("a");
        let b = tabs.open("b");
        tabs.select(TabId(1));
        let c = tabs.open("c");
        assert_eq!(ids(&tabs), [1, c.0, b.0]);
        assert_eq!(tabs.current().address, "c");
    }

    #[test]
    fn a_link_opens_behind_just_after_its_page() {
        let mut tabs = Tabs::new("a");
        let b = tabs.open("b");
        tabs.select(TabId(1));
        let c = tabs.open_after(TabId(1), "c", false);
        assert_eq!(ids(&tabs), [1, c.0, b.0]);
        assert_eq!(tabs.current().id, TabId(1), "the page stays in front");
        tabs.select(b);
        tabs.open_after(TabId(1), "d", false);
        assert_eq!(tabs.current().id, b, "a tab opened before it keeps it in front");
    }

    #[test]
    fn closing_the_tab_in_front_gives_way_to_the_next_else_the_one_before() {
        let mut tabs = Tabs::new("a");
        let b = tabs.open("b");
        let c = tabs.open("c");
        tabs.select(b);
        assert_eq!(tabs.close(b), Some(c), "the next");
        assert_eq!(tabs.close(c), Some(TabId(1)), "the last closed: the one before");
        assert_eq!(tabs.close(TabId(1)), None, "the last tab ends the window");
        assert_eq!(ids(&tabs), [1]);
    }

    #[test]
    fn closing_a_tab_behind_keeps_the_one_in_front() {
        let mut tabs = Tabs::new("a");
        let b = tabs.open("b");
        assert_eq!(tabs.close(TabId(1)), Some(b));
        assert_eq!(tabs.current().id, b);
    }

    #[test]
    fn stepping_goes_round_and_a_place_past_the_end_is_the_last() {
        let mut tabs = Tabs::new("a");
        tabs.open("b");
        let c = tabs.open("c");
        assert_eq!(tabs.step(1), TabId(1));
        assert_eq!(tabs.step(-1), c);
        assert_eq!(tabs.select_place(8), c);
    }

    #[test]
    fn a_moved_tab_keeps_the_one_in_front() {
        let mut tabs = Tabs::new("a");
        let b = tabs.open("b");
        let c = tabs.open("c");
        tabs.move_to(c, 0);
        assert_eq!(ids(&tabs), [c.0, 1, b.0]);
        assert_eq!(tabs.current().id, c);
    }

    #[test]
    fn a_tab_says_its_title_else_its_address_and_a_blank_one_nothing() {
        let mut tabs = Tabs::new("https://example.com/");
        assert_eq!(tabs.current().label(), Some("https://example.com/"));
        tabs.get_mut(TabId(1)).unwrap().title = "Example".into();
        assert_eq!(tabs.current().label(), Some("Example"));
        tabs.open(address::BLANK);
        assert_eq!(tabs.current().label(), None);
    }
}
