//! What the browser's commands do, whether a shortcut, a button on the bar
//! or the menu gives them: tabs opened, shown and closed, the page sent
//! back or forward, made larger or smaller, printed, inspected.

use super::{Effect, Focus, Way, Window};
use crate::address;
use crate::field::Field;
use crate::keys::Command;
use crate::popup::Kind;
use crate::tabs::{NORMAL_ZOOM, TabId};
use crate::window_buttons::WindowButton;

/// The zooms a page steps through, in percent: other browsers' steps.
const ZOOMS: [u16; 13] = [30, 50, 67, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];

impl Window {
    pub(super) fn command(&mut self, command: Command) -> Vec<Effect> {
        let (count, tab) = (self.tabs.all().len(), self.tabs.current().id);
        match command {
            Command::NewTab => self.new_tab(),
            Command::CloseTab => self.close_tab(tab),
            Command::FocusAddress => self.edit_address(),
            Command::NextTab => self.step_tab(1),
            Command::PreviousTab => self.step_tab(-1),
            Command::TabAt(place) if place < count => {
                let tab = self.tabs.all()[place].id;
                self.show_tab(tab)
            }
            Command::TabAt(_) => Vec::new(),
            Command::LastTab => self.show_tab(self.tabs.all()[count - 1].id),
            Command::Back => self.go(Way::Back),
            Command::Forward => self.go(Way::Forward),
            Command::Reload => self.go(Way::Reload),
            Command::NewWindow => vec![Effect::NewWindow { private: false }],
            Command::NewPrivateWindow => vec![Effect::NewWindow { private: true }],
            Command::Settings => self.open_settings(),
            Command::Update => self.open_update(),
            Command::ZoomIn => self.zoom(next_zoom(self.tabs.current().zoom, true)),
            Command::ZoomOut => self.zoom(next_zoom(self.tabs.current().zoom, false)),
            Command::ZoomReset => self.zoom(NORMAL_ZOOM),
            Command::Find => self.open_find(),
            Command::FindNext => self.find_again(true),
            Command::FindPrevious => self.find_again(false),
            Command::Print => vec![Effect::Print(tab)],
            Command::Downloads => self.toggle_popup(Kind::Downloads),
            Command::Inspect => vec![Effect::Inspect(tab)],
            Command::Bookmark => self.bookmark(),
            Command::Desktop => self.toggle_desktop(),
        }
    }

    /// The page in front kept as a bookmark, or let go; only the web's.
    fn bookmark(&mut self) -> Vec<Effect> {
        let shown = self.tabs.current();
        if shown.address.starts_with("http") {
            let (uri, title) = (shown.address.clone(), shown.title.clone());
            let mut profile = self.profile_mut();
            profile.bookmarks.toggle(&uri, &title);
            profile.changed();
        }
        Vec::new()
    }

    /// The newer release's page opened in a tab, when one is out.
    fn open_update(&mut self) -> Vec<Effect> {
        let page = match self.profile().updates.state() {
            crate::updates::State::Available(release) => Some(release.page.clone()),
            _ => None,
        };
        page.map_or_else(Vec::new, |page| self.open_addresses(&[page]))
    }

    /// The field given the keyboard, holding the page's address all
    /// selected, so that typing replaces it.
    pub(super) fn edit_address(&mut self) -> Vec<Effect> {
        let mut field = Field::default();
        field.set(address::shown(&self.tabs.current().address));
        field.select_all();
        self.address = Some(field);
        self.focus = Focus::Address;
        vec![Effect::FocusBar]
    }

    /// The tab `id` put in front and given the keyboard; finding in the
    /// one before given up.
    pub(super) fn show_tab(&mut self, id: TabId) -> Vec<Effect> {
        let mut effects = self.close_find();
        self.tabs.select(id);
        self.focus = Focus::Page;
        effects.extend([Effect::Show(id), Effect::FocusPage(id)]);
        effects
    }

    fn step_tab(&mut self, by: isize) -> Vec<Effect> {
        let before = self.tabs.current().id;
        let tab = self.tabs.step(by);
        self.tabs.select(before);
        self.show_tab(tab)
    }

    /// A blank tab opened after the one in front, its field ready.
    pub(super) fn new_tab(&mut self) -> Vec<Effect> {
        let mut effects = self.close_find();
        let tab = self.tabs.open(address::START);
        effects.extend(self.open_page(tab, address::START));
        effects.push(Effect::Show(tab));
        effects.extend(self.edit_address());
        effects
    }

    /// A tab for each address, after the last, the first in front and
    /// given the keyboard.
    pub(super) fn open_addresses(&mut self, addresses: &[String]) -> Vec<Effect> {
        let search = self.search();
        let uris: Vec<String> = addresses
            .iter()
            .filter_map(|text| address::resolve_searching(text, self.exists, search))
            .collect();
        let mut effects = self.close_find();
        effects.extend(self.close_popup());
        let mut first = None;
        for uri in uris {
            let last = self.tabs.all().last().map_or(self.tabs.current().id, |tab| tab.id);
            let tab = self.tabs.open_after(last, &uri, false);
            effects.extend(self.open_page(tab, &uri));
            first.get_or_insert(tab);
        }
        if let Some(tab) = first {
            self.tabs.select(tab);
            effects.extend([Effect::Show(tab), Effect::FocusPage(tab)]);
        }
        effects
    }

    /// The tab `id` closed, its questions refused; the window closed with
    /// its last tab.
    pub(super) fn close_tab(&mut self, id: TabId) -> Vec<Effect> {
        let was_front = self.tabs.current().id == id;
        self.forget_page(id);
        let mut effects: Vec<Effect> = self
            .prompts
            .forget(id)
            .into_iter()
            .map(|asked| Effect::Answer { id: asked, allow: false })
            .collect();
        match self.tabs.close(id) {
            Some(front) if was_front => {
                self.find = None;
                self.focus = Focus::Page;
                effects.extend([Effect::Close(id), Effect::Show(front), Effect::FocusPage(front)]);
            }
            Some(_) => effects.push(Effect::Close(id)),
            None => effects.push(Effect::Window(WindowButton::Close)),
        }
        effects
    }

    /// The page in front sent `way`, if it can go there: an app's Back
    /// first, then its page's own history, then the addresses the tab
    /// showed before or after it.
    pub(super) fn go(&mut self, way: Way) -> Vec<Effect> {
        if self.go_app(way) {
            return Vec::new();
        }
        let tab = self.tabs.current();
        let own = match way {
            Way::Back => tab.history.back,
            Way::Forward => tab.history.forward,
            Way::Reload | Way::Stop => true,
        };
        match way {
            _ if own => vec![Effect::Go { tab: tab.id, way }],
            Way::Back => self.travel(true),
            Way::Forward => self.travel(false),
            Way::Reload | Way::Stop => Vec::new(),
        }
    }

    /// The page in front drawn `percent` large.
    pub(super) fn zoom(&mut self, percent: u16) -> Vec<Effect> {
        let id = self.tabs.current().id;
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.zoom = percent;
        }
        if let Some(app) = self.apps.get_mut(&id) {
            app.touch();
            return Vec::new();
        }
        vec![Effect::Zoom { tab: id, percent }]
    }
}

/// The zoom a step from `zoom` comes to: the next of [`ZOOMS`] up or down,
/// staying at either end.
pub(crate) fn next_zoom(zoom: u16, up: bool) -> u16 {
    if up {
        ZOOMS.iter().copied().find(|step| *step > zoom).unwrap_or(ZOOMS[ZOOMS.len() - 1])
    } else {
        ZOOMS.iter().rev().copied().find(|step| *step < zoom).unwrap_or(ZOOMS[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_as_other_browsers_step_and_stops_at_its_ends() {
        assert_eq!(next_zoom(100, true), 110);
        assert_eq!(next_zoom(100, false), 90);
        assert_eq!(next_zoom(105, true), 110, "a zoom between steps goes to the next");
        assert_eq!(next_zoom(300, true), 300);
        assert_eq!(next_zoom(30, false), 30);
    }
}
