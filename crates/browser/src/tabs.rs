//! The window's tabs: their order, which is in front, and what each page
//! has said about itself — its title, its address, whether it is loading
//! and whether it can go back or forward.

use crate::address;

/// A tab, by a number it keeps for its life whatever its place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// What a tab's page has said about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub title: String,
    pub address: String,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
}

impl Tab {
    fn new(id: TabId, address: &str) -> Self {
        Self { id, address: address.to_owned(), ..Self::default() }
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
        let id = TabId(self.next);
        self.next += 1;
        self.current += 1;
        self.list.insert(self.current, Tab::new(id, address));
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
