//! The start page in a window's tabs: drawn from the store as it is, a
//! click on it opening, installing, showing or removing an app, or letting
//! it do a need.

use super::{Effect, Outcome, Window};
use crate::address;
use crate::apps::AppInput;
use crate::start::Action;
use crate::tabs::TabId;

impl Window {
    /// The start page made to show the store as it is now.
    pub(super) fn show_start(&mut self) {
        let profile = self.profile.borrow();
        let history = self.own_history.as_ref().unwrap_or(&profile.history);
        if let Err(error) = self.start_page.show(&profile.store, (history, &profile.bookmarks)) {
            eprintln!("bek-browser: {error}");
        }
        drop(profile);
        self.redraws.start = true;
    }

    /// What a person did to the start page in `tab`.
    pub(super) fn start_input(&mut self, tab: TabId, input: &AppInput) -> Outcome {
        let fonts = &mut self.fonts;
        let effects = match input {
            AppInput::Press { at } => {
                self.start_page.press(fonts, Some(*at));
                Vec::new()
            }
            AppInput::Release { at } => {
                self.start_page.press(fonts, None);
                let action = self.start_page.action_at(fonts, *at);
                action.map_or_else(Vec::new, |action| self.act_on_start(tab, action))
            }
            AppInput::Move { at } => {
                self.redraws.start |= self.start_page.hover(fonts, Some(*at)).1;
                Vec::new()
            }
            AppInput::Leave => {
                self.redraws.start |= self.start_page.hover(fonts, None).1;
                Vec::new()
            }
            AppInput::Scroll { at, dx, dy } => {
                self.redraws.start |= self.start_page.scroll(*at, (*dx, *dy));
                Vec::new()
            }
            AppInput::Key(_) | AppInput::Text(_) => Vec::new(),
        };
        self.redraws.start = true;
        Outcome::taken(effects)
    }

    /// What a click on the start page does.
    fn act_on_start(&mut self, tab: TabId, action: Action) -> Vec<Effect> {
        let effects = match action {
            Action::Open(name) => {
                let uri = format!("{}{name}", address::APP);
                if let Some(shown) = self.tabs.get_mut(tab) {
                    shown.address.clone_from(&uri);
                }
                self.load_in(tab, &uri)
            }
            Action::Visit(uri) => {
                if let Some(shown) = self.tabs.get_mut(tab) {
                    shown.address.clone_from(&uri);
                }
                self.load_in(tab, &uri)
            }
            Action::Install(name) => {
                self.profile_mut().store.install(&name);
                Vec::new()
            }
            Action::Details(name) => {
                self.start_page.open_details(Some(name));
                Vec::new()
            }
            Action::Home => {
                self.start_page.open_details(None);
                Vec::new()
            }
            Action::Allow { app, need, on } => {
                self.profile_mut().store.allow(&app, &need, on);
                Vec::new()
            }
            Action::Remove(name) => {
                if self.start_page.press_remove() {
                    self.profile_mut().store.remove(&name);
                    self.start_page.open_details(None);
                }
                Vec::new()
            }
        };
        self.profile_mut().changed();
        effects
    }
}
