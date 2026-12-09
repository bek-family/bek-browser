//! Where Back and Forward go when the page in front cannot go there
//! itself: the addresses its tab showed before and after it. A web page
//! keeps its own history while its tab shows the web; a tab that goes from
//! a site to an app, or from the start page to either, keeps the address
//! it leaves, so that Back comes to it again.

use super::{Effect, Window};
use crate::address;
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
