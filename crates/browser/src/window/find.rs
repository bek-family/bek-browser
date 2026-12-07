//! Finding in the page: the row below the toolbar opens with its field
//! ready, the page looks as each letter is typed, Enter goes to the next
//! match (Shift: the one before), Escape gives it up.

use super::{Effect, Find, Focus, Window};

impl Window {
    /// The find row opened (or given the keyboard again), what it holds all
    /// selected; looked for again if it holds anything.
    pub(super) fn open_find(&mut self) -> Vec<Effect> {
        let find = self.find.get_or_insert_with(Find::default);
        find.field.select_all();
        self.focus = Focus::Find;
        let mut effects = vec![Effect::FocusBar];
        if !find.field.text().is_empty() {
            let (tab, text) = (self.tabs.current().id, find.field.text().to_owned());
            effects.push(Effect::Find { tab, text });
        }
        effects
    }

    /// The next match shown (the one before, when not `forward`); the row
    /// opened when it is not.
    pub(super) fn find_again(&mut self, forward: bool) -> Vec<Effect> {
        let Some(find) = &self.find else {
            return self.open_find();
        };
        if find.field.text().is_empty() {
            return Vec::new();
        }
        let tab = self.tabs.current().id;
        vec![if forward { Effect::FindNext(tab) } else { Effect::FindPrevious(tab) }]
    }

    /// The find row closed, the page's matches no longer marked.
    pub(super) fn close_find(&mut self) -> Vec<Effect> {
        if self.focus == Focus::Find {
            self.focus = Focus::Page;
        }
        match self.find.take() {
            Some(_) => vec![Effect::FindDone(self.tabs.current().id)],
            None => Vec::new(),
        }
    }

    /// What is looked for changed: the page looks again, or stops looking
    /// once nothing is left.
    pub(super) fn find_changed(&mut self) -> Vec<Effect> {
        let tab = self.tabs.current().id;
        let Some(find) = &mut self.find else {
            return Vec::new();
        };
        find.matches = None;
        if find.field.text().is_empty() {
            return vec![Effect::FindDone(tab)];
        }
        vec![Effect::Find { tab, text: find.field.text().to_owned() }]
    }
}
