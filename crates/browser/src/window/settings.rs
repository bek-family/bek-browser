//! The settings page in a window's tabs: opened once (Settings in the
//! menu goes to the tab that shows it), a click on it changing a setting,
//! kept at once and carried out.

use std::time::Instant;

use super::{Effect, Outcome, Window};
use crate::address;
use crate::apps::AppInput;
use crate::settings_page::{About, Change};
use crate::tabs::TabId;

/// The settings' tab's title, in English.
const TITLE: &str = "Settings";

impl Window {
    /// The settings shown: the tab that shows them put in front, or a new
    /// one opened.
    pub(super) fn open_settings(&mut self) -> Vec<Effect> {
        if let Some(&tab) = self.settings_tabs.iter().next() {
            return self.show_tab(tab);
        }
        let mut effects = self.close_find();
        let tab = self.tabs.open(address::SETTINGS);
        effects.extend(self.open_page(tab, address::SETTINGS));
        effects.extend([Effect::Show(tab), Effect::FocusPage(tab)]);
        effects
    }

    /// The settings page made to show the settings as they are.
    pub(super) fn show_settings(&mut self) {
        let profile = self.profile.borrow();
        let about =
            About { updates: profile.updates.state(), default_browser: self.default_browser };
        if let Err(error) = self.settings_page.show(&profile.settings, about) {
            eprintln!("bek-browser: {error}");
        }
        drop(profile);
        self.redraws.start = true;
    }

    /// What a person did to the settings page.
    pub(super) fn settings_input(&mut self, input: &AppInput) -> Outcome {
        let fonts = &mut self.fonts;
        let effects = match input {
            AppInput::Press { at, .. } => {
                self.settings_page.press(fonts, Some(*at));
                Vec::new()
            }
            AppInput::Release { .. } if self.settings_page.release(Instant::now()) => Vec::new(),
            AppInput::Release { at } => {
                let profile = self.profile.borrow();
                let about = About {
                    updates: profile.updates.state(),
                    default_browser: self.default_browser,
                };
                let change = self.settings_page.change_at(fonts, *at, (&profile.settings, about));
                drop(profile);
                change.map_or_else(Vec::new, |change| self.change(change))
            }
            AppInput::Move { at } => {
                let moved = self.settings_page.drag(*at, Instant::now());
                self.redraws.start |=
                    moved.unwrap_or_else(|| self.settings_page.hover(fonts, Some(*at)).1);
                Vec::new()
            }
            AppInput::Leave => {
                self.redraws.start |= self.settings_page.hover(fonts, None).1;
                Vec::new()
            }
            AppInput::Scroll { at, dx, dy } => {
                self.redraws.start |= self.settings_page.scroll(*at, (*dx, *dy));
                Vec::new()
            }
            _ => Vec::new(),
        };
        self.redraws.start = true;
        Outcome::taken(effects)
    }

    /// The tabs that show the settings titled in the window's language.
    pub(super) fn title_settings(&mut self) {
        let title = self.language.text(TITLE).to_owned();
        for &tab in &self.settings_tabs {
            if let Some(shown) = self.tabs.get_mut(tab) {
                shown.title.clone_from(&title);
            }
        }
    }

    /// A setting changed and kept, or something cleared: every window
    /// shows it ([`Effect::Shared`] is the platform's to carry out), and
    /// the platform clears the sites' data. Or the browser itself: updates
    /// looked for, or a newer one's page opened; the browser made the
    /// default.
    pub(super) fn change(&mut self, change: Change) -> Vec<Effect> {
        self.settings_page.cleared(&change);
        let effects = match &change {
            Change::ClearSiteData => vec![Effect::ClearSiteData],
            Change::MakeDefault => vec![Effect::MakeDefault],
            Change::GetUpdate(release) => self.open_addresses(std::slice::from_ref(&release.page)),
            _ => Vec::new(),
        };
        let mut profile = self.profile.borrow_mut();
        match change {
            Change::Search(search) => profile.settings.search = search,
            Change::Look(look) => profile.settings.look = look,
            Change::Language(language) => profile.settings.language = language,
            Change::OnStart(on_start) => profile.settings.on_start = on_start,
            Change::BlockTrackers(on) => profile.settings.block_trackers = on,
            Change::ClearHistory => {
                profile.history.clear();
                if let Some(own) = &mut self.own_history {
                    own.clear();
                }
            }
            Change::CheckUpdates => profile.updates.check(),
            Change::ClearSiteData | Change::GetUpdate(_) | Change::MakeDefault => {}
        }
        profile.settings.save();
        profile.changed();
        effects
    }

    /// Whether `tab` shows the settings.
    pub(super) fn shows_settings(&self, tab: TabId) -> bool {
        self.settings_tabs.contains(&tab)
    }
}
