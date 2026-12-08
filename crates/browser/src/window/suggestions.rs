//! What the address field could go to, below it as it is typed in: worked
//! out again at each change of the text, chosen with the arrows or a
//! click, gone to with Enter.

use super::{Effect, Window};
use crate::popup::Kind;
use crate::suggest;

impl Window {
    /// The suggestions for what the field holds now, shown below it, or
    /// put away when there are none.
    pub(super) fn suggest(&mut self) -> Vec<Effect> {
        let text = self.address.as_ref().map(|field| field.text().to_owned()).unwrap_or_default();
        let profile = self.profile.borrow();
        let history = self.own_history.as_ref().unwrap_or(&profile.history);
        let search = profile.settings.search.prefix();
        self.suggestions =
            suggest::suggestions(&text, (history, &profile.bookmarks), self.exists, search);
        drop(profile);
        self.selected = None;
        let open = self.popup.as_ref().is_some_and(|popup| popup.kind == Kind::Suggestions);
        match (self.suggestions.is_empty(), open) {
            (true, true) => self.close_popup(),
            (true, false) => Vec::new(),
            (false, true) => {
                self.refresh_popup();
                Vec::new()
            }
            (false, false) => self.open_popup(Kind::Suggestions),
        }
    }

    /// The suggestions put away.
    pub(super) fn put_suggestions_away(&mut self) -> Vec<Effect> {
        self.suggestions.clear();
        self.selected = None;
        if self.popup.as_ref().is_some_and(|popup| popup.kind == Kind::Suggestions) {
            return self.close_popup();
        }
        Vec::new()
    }

    /// The choice moved `by` (Down: 1, Up: -1), from none to the first or
    /// the last, and past either end to none.
    pub(super) fn choose(&mut self, by: isize) {
        let count = self.suggestions.len() as isize;
        if count == 0 {
            return;
        }
        let next = match self.selected {
            None if by > 0 => 0,
            None => count - 1,
            Some(place) => place as isize + by,
        };
        self.selected = (0..count).contains(&next).then_some(next as usize);
    }

    /// Where the chosen suggestion goes, if one is chosen.
    pub(super) fn chosen(&self) -> Option<String> {
        self.selected.and_then(|place| self.suggestions.get(place)).map(|found| found.uri.clone())
    }

    /// The suggestion at `place` gone to in the tab in front.
    pub(super) fn go_to_suggestion(&mut self, place: usize) -> Vec<Effect> {
        let Some(uri) = self.suggestions.get(place).map(|found| found.uri.clone()) else {
            return Vec::new();
        };
        let tab = self.tabs.current().id;
        if let Some(shown) = self.tabs.get_mut(tab) {
            shown.address.clone_from(&uri);
        }
        let mut effects = self.load_in(tab, &uri);
        effects.extend(self.leave_field());
        effects
    }
}
