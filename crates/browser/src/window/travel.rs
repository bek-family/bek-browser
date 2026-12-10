//! Where Back and Forward go when the page in front cannot go there
//! itself: the addresses its tab showed before and after it. A web page
//! keeps its own history while its tab shows the web; a tab that goes from
//! a site to an app, or from the start page to either, keeps the address
//! it leaves, so that Back comes to it again.

use super::{Effect, Focus, Outcome, Way, Window};
use crate::address;
use crate::apps::AppTab;
use crate::input::{Key, Modifiers};
use crate::tabs::TabId;

impl Window {
    /// `tab` sent to `uri` as a person sends it — typed, picked, a tap on
    /// the start page — the address it leaves kept to go back to, unless
    /// the web page it shows keeps it itself.
    pub(super) fn go_to(&mut self, tab: TabId, uri: &str) -> Vec<Effect> {
        let native =
            |uri: &str| address::is_app(uri) || uri == address::START || uri == address::SETTINGS;
        let the_webs = !self.native(tab) && !native(uri);
        if let Some(shown) = self.tabs.get_mut(tab) {
            let leaving = std::mem::replace(&mut shown.address, uri.to_owned());
            shown.later.clear();
            if !the_webs {
                if leaving != address::BLANK && leaving != uri {
                    shown.earlier.push(leaving);
                }
                shown.forget_what_the_page_said();
            }
        }
        self.load_in(tab, uri)
    }

    /// A phone's Back: a field of the bar given up, with its suggestions;
    /// an open popup closed; else the page in front sent back, where it can
    /// go back, and on a phone to the start page where it cannot. Not taken
    /// when it cannot.
    pub(super) fn back(&mut self) -> Outcome {
        if self.focus != Focus::Page {
            return self.key(Key::Escape, Modifiers::NONE);
        }
        if self.popup.is_some() {
            return Outcome::taken(self.close_popup());
        }
        let current = self.tabs.current();
        let takes_back = self.apps.get_mut(&current.id).is_some_and(AppTab::takes_back);
        if current.history.back || !current.earlier.is_empty() || takes_back {
            return Outcome::taken(self.go(Way::Back));
        }
        // A phone's start page is its home: a tab with nowhere else to go
        // back to goes there, and only the start page itself leaves.
        if self.frame.phone && current.address != address::START {
            let id = current.id;
            return Outcome::taken(self.home(id));
        }
        Outcome::default()
    }

    /// `tab` sent to the start page as to its home, not along its history:
    /// Back there leaves, Forward comes back.
    fn home(&mut self, id: TabId) -> Vec<Effect> {
        if let Some(tab) = self.tabs.get_mut(id) {
            let leaving = std::mem::replace(&mut tab.address, address::START.to_owned());
            tab.later = vec![leaving];
            tab.forget_what_the_page_said();
        }
        let mut effects = self.load_in(id, address::START);
        effects.push(Effect::FocusPage(id));
        effects
    }

    /// The tab in front sent back (or forward) to the address it showed
    /// before (after) the one it shows, which goes the other way.
    pub(super) fn travel(&mut self, back: bool) -> Vec<Effect> {
        let id = self.tabs.current().id;
        let Some(tab) = self.tabs.get_mut(id) else {
            return Vec::new();
        };
        let (from, to) = if back {
            (&mut tab.earlier, &mut tab.later)
        } else {
            (&mut tab.later, &mut tab.earlier)
        };
        let Some(uri) = from.pop() else {
            return Vec::new();
        };
        to.push(std::mem::replace(&mut tab.address, uri.clone()));
        tab.forget_what_the_page_said();
        let mut effects = self.load_in(id, &uri);
        effects.push(Effect::FocusPage(id));
        effects
    }
}
