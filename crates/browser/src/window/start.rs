//! The start page in a window's tabs: drawn from the store as it is, a
//! click on it opening, installing, showing or removing an app, or letting
//! it do a need.

use std::time::Instant;

use super::{Effect, Outcome, Window};
use crate::address;
use crate::apps::AppInput;
use crate::start::Action;
use crate::tabs::TabId;

impl Window {
    /// Remove pressed on the app `name`'s page: the second time, the app
    /// removed, with what it kept and its entry on the desktop.
    fn remove_app(&mut self, name: &str) {
        if !self.start_page.press_remove() {
            return;
        }
        let mut profile = self.profile_mut();
        profile.store.remove(name);
        if let Err(error) = profile.desktop.remove(name) {
            eprintln!("bek-browser: {error}");
        }
        drop(profile);
        self.start_page.open_details(None);
    }

    /// The start page in `tab` left for `uri`: an app's, or a site's.
    fn go_from_start(&mut self, tab: TabId, uri: &str) -> Vec<Effect> {
        self.go_to(tab, uri)
    }

    /// The start page made to show the store as it is now.
    pub(super) fn show_start(&mut self) {
        let profile = self.profile.borrow();
        let history = self.own_history.as_ref().unwrap_or(&profile.history);
        let sites = (history, &profile.bookmarks);
        if let Err(error) = self.start_page.show(&profile.store, sites, &profile.desktop) {
            eprintln!("bek-browser: {error}");
        }
        drop(profile);
        self.redraws.start = true;
    }

    /// What a person did to the start page in `tab`.
    pub(super) fn start_input(&mut self, tab: TabId, input: &AppInput) -> Outcome {
        let fonts = &mut self.fonts;
        let effects = match input {
            AppInput::Press { at, .. } => {
                self.start_page.press(fonts, Some(*at));
                Vec::new()
            }
            AppInput::Release { .. } if self.start_page.release(Instant::now()) => Vec::new(),
            AppInput::Release { at } => {
                let action = self.start_page.action_at(fonts, *at);
                action.map_or_else(Vec::new, |action| self.act_on_start(tab, action))
            }
            AppInput::Move { at } => {
                let moved = self.start_page.drag(*at, Instant::now());
                self.redraws.start |=
                    moved.unwrap_or_else(|| self.start_page.hover(fonts, Some(*at)).1);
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
            _ => Vec::new(),
        };
        self.redraws.start = true;
        Outcome::taken(effects)
    }

    /// What a click on the start page does.
    fn act_on_start(&mut self, tab: TabId, action: Action) -> Vec<Effect> {
        let effects = match action {
            Action::Open(name) => self.go_from_start(tab, &format!("{}{name}", address::APP)),
            Action::Visit(uri) => self.go_from_start(tab, &uri),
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
                self.remove_app(&name);
                Vec::new()
            }
            Action::Desktop(name) => {
                self.toggle_desktop_of(&name);
                Vec::new()
            }
        };
        self.profile_mut().changed();
        effects
    }
}
