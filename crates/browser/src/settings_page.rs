//! The settings page (`bek://settings`): each setting a group of choices —
//! what searches, light or dark, the language, what a start opens — and
//! the privacy ones: blocking trackers, clearing history and site data;
//! then the browser itself: its version, whether a newer one is out,
//! whether it is the default browser. A page of Bek's engine
//! (`ui/settings.html`), drawn by the browser.

use std::time::Instant;

use render::{Canvas, Fonts};

use crate::input::Cursor;
use crate::language::Language;
use crate::settings::{Look, OnStart, Search, Settings};
use crate::updates::{self, Release};
use crate::view::{Error, View};

const MARKUP: &str = include_str!("../ui/settings.html");
const STYLE: &str = include_str!("../ui/settings.css");

/// What a click on the settings page does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Search(Search),
    Look(Look),
    /// The browser's language; `None`: the desktop's.
    Language(Option<String>),
    OnStart(OnStart),
    BlockTrackers(bool),
    ClearHistory,
    ClearSiteData,
    /// Whether a newer browser is out asked now.
    CheckUpdates,
    /// The newer release's page opened, to download it.
    GetUpdate(Release),
    /// The browser made the desktop's default.
    MakeDefault,
}

/// What the page tells of the browser itself: whether a newer one is out,
/// and whether it is the desktop's default (`None`: the desktop's settings
/// say, not the browser).
#[derive(Clone, Copy, Debug)]
pub struct About<'a> {
    pub updates: &'a updates::State,
    pub default_browser: Option<bool>,
}

/// The page, and what it has cleared since it was opened.
pub struct SettingsPage {
    view: View,
    cleared_history: bool,
    cleared_data: bool,
}

impl SettingsPage {
    /// The page as its files describe it.
    ///
    /// # Errors
    ///
    /// When its markup or stylesheet is wrong: a fault of the build.
    pub fn new(language: Language) -> Result<Self, Error> {
        let view = View::new(MARKUP, STYLE, language)?;
        Ok(Self { view, cleared_history: false, cleared_data: false })
    }

    /// The page in `language`, scrolled as it was.
    ///
    /// # Errors
    ///
    /// As [`SettingsPage::new`].
    pub fn translate(&mut self, language: Language) -> Result<(), Error> {
        self.view = self.view.translated(MARKUP, STYLE, language)?;
        Ok(())
    }

    /// The page made to show `settings`, and `about` the browser.
    ///
    /// # Errors
    ///
    /// Never in practice: attributes' changes.
    pub fn show(&mut self, settings: &Settings, about: About) -> Result<(), Error> {
        self.show_choices(settings)?;
        self.show_about(about)
    }

    fn show_choices(&mut self, settings: &Settings) -> Result<(), Error> {
        let language = settings.language.as_deref().unwrap_or("desktop");
        let on_start = if settings.on_start == OnStart::Last { "last" } else { "start" };
        let chosen = [
            ("search", settings.search.name()),
            ("look", settings.look.name()),
            ("language", language),
            ("on-start", on_start),
        ];
        for choice in self.view.document.query_all(page::dom::ROOT, ".choice") {
            let control = self.view.document.get_attribute(choice, "data-control");
            let value = self.view.document.get_attribute(choice, "data-value");
            let on = chosen.iter().any(|(name, chose)| {
                control.as_deref() == Some(name) && value.as_deref() == Some(chose)
            });
            if let Some(radio) =
                self.view.document.query_all(choice, "input[type=radio]").first().copied()
            {
                self.check(radio, on)?;
            }
        }
        let block = self.view.find("block")?;
        self.check(block, settings.block_trackers)?;
        let cleared = self.view.words("word-cleared")?;
        for (id, done) in
            [("cleared-history", self.cleared_history), ("cleared-data", self.cleared_data)]
        {
            let hint = self.view.find(id)?;
            self.view.write(hint, if done { &cleared } else { "" })?;
        }
        Ok(())
    }

    fn show_about(&mut self, about: About) -> Result<(), Error> {
        let version = self.view.find("version")?;
        self.view.write(version, env!("CARGO_PKG_VERSION"))?;
        let (label, action) = match about.updates {
            updates::State::NotChecked => (self.view.words("word-not-checked")?, "word-check"),
            updates::State::Checking => (self.view.words("word-checking")?, ""),
            updates::State::UpToDate => (self.view.words("word-up-to-date")?, "word-check"),
            updates::State::Available(release) => {
                let out = self.view.words("word-update-out")?;
                (out.replace("{version}", &release.version), "word-update-get")
            }
            updates::State::Failed(_) => (self.view.words("word-update-failed")?, "word-check"),
            updates::State::ByFlatpak => (self.view.words("word-by-flatpak")?, ""),
        };
        self.label("updates", &label, action)?;
        let (label, action) = match about.default_browser {
            Some(true) => ("word-default-is", ""),
            Some(false) => ("word-default-not", "word-default-make"),
            None => ("word-default-desktop", ""),
        };
        let label = self.view.words(label)?;
        self.label("default", &label, action)
    }

    /// The row `id` saying `label`, and on its right the words `action`
    /// names (nothing for none).
    fn label(&mut self, id: &str, label: &str, action: &str) -> Result<(), Error> {
        let node = self.view.find(id)?;
        self.view.write(node, label)?;
        let action = if action.is_empty() { String::new() } else { self.view.words(action)? };
        let node = self.view.find(&format!("{id}-action"))?;
        Ok(self.view.write(node, &action)?)
    }

    /// What was cleared, shown so.
    pub fn cleared(&mut self, change: &Change) {
        match change {
            Change::ClearHistory => self.cleared_history = true,
            Change::ClearSiteData => self.cleared_data = true,
            _ => {}
        }
    }

    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool, scale: f32) {
        self.view.draw(canvas, fonts, dark, scale);
    }

    /// What a click at a place changes, `settings` and `about` being what
    /// they are.
    pub fn change_at(
        &mut self,
        fonts: &mut Fonts,
        at: (f32, f32),
        (settings, about): (&Settings, About),
    ) -> Option<Change> {
        let (node, control) = self.view.control_at(fonts, at)?;
        let value = self.view.document.get_attribute(node, "data-value").unwrap_or_default();
        Some(match control.as_str() {
            "search" => Change::Search(Search::named(&value)?),
            "look" => Change::Look(Look::named(&value)?),
            "language" => Change::Language((value != "desktop").then_some(value)),
            "on-start" => {
                Change::OnStart(if value == "last" { OnStart::Last } else { OnStart::Start })
            }
            "block" => Change::BlockTrackers(!settings.block_trackers),
            "clear-history" => Change::ClearHistory,
            "clear-data" => Change::ClearSiteData,
            "updates" => match about.updates {
                updates::State::Available(release) => Change::GetUpdate(release.clone()),
                updates::State::Checking | updates::State::ByFlatpak => return None,
                _ => Change::CheckUpdates,
            },
            "make-default" if about.default_browser == Some(false) => Change::MakeDefault,
            _ => return None,
        })
    }

    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        self.view.hover(fonts, at)
    }

    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        self.view.press(fonts, at);
    }

    /// The press held moved to `at` at `now`: the page scrolled once it is
    /// a drag. `None` with nothing held; else whether the page moved.
    pub fn drag(&mut self, at: (f32, f32), now: Instant) -> Option<bool> {
        self.view.drag(at, now)
    }

    /// The press let go at `now`: whether it was a drag, which clicks
    /// nothing and may leave the page moving on.
    pub fn release(&mut self, now: Instant) -> bool {
        self.view.release(now)
    }

    /// The page a drag left moving moved on to `now`: whether it moved.
    pub fn fling(&mut self, now: Instant) -> bool {
        self.view.fling(now)
    }

    /// When the page a drag left moving next moves, while it does.
    #[must_use]
    pub fn next_frame(&self) -> Option<Instant> {
        self.view.next_frame()
    }

    pub fn scroll(&mut self, at: (f32, f32), by: (f32, f32)) -> bool {
        self.view.scroll_at(at, by)
    }

    /// The page's text: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.view.document.outline()
    }

    fn check(&mut self, input: page::dom::NodeId, on: bool) -> Result<(), Error> {
        if on {
            self.view.document.set_attribute(input, "checked", "")?;
        } else {
            self.view.document.remove_attribute(input, "checked")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The middle of the element `selector` finds, as last drawn.
    fn middle(page: &SettingsPage, selector: &str) -> (f32, f32) {
        let node = page.view.find_in(page::dom::ROOT, selector).unwrap();
        let shown = page.view.on_screen(node).unwrap();
        (shown.x + 40.0, shown.y + shown.height / 2.0)
    }

    #[test]
    fn the_page_shows_the_settings_and_a_click_on_a_choice_changes_it() {
        let (mut page, mut fonts) = (SettingsPage::new(Language::English).unwrap(), Fonts::new());
        let settings = Settings { search: Search::Google, ..Settings::default() };
        let about = About { updates: &updates::State::UpToDate, default_browser: Some(false) };
        page.show(&settings, about).unwrap();
        page.draw(&mut Canvas::new(800, 1800), &mut fonts, false, 1.0);
        let at = middle(&page, "[data-value=yandex]");
        let clicked = page.change_at(&mut fonts, at, (&settings, about));
        assert_eq!(clicked, Some(Change::Search(Search::Yandex)));
        let at = middle(&page, "[data-control=block]");
        let clicked = page.change_at(&mut fonts, at, (&settings, about));
        assert_eq!(clicked, Some(Change::BlockTrackers(false)));
        let outline = page.outline().join("\n");
        assert!(outline.contains("It is up to date") && outline.contains("Make it the default"));
        let at = middle(&page, "[data-control=make-default]");
        assert_eq!(page.change_at(&mut fonts, at, (&settings, about)), Some(Change::MakeDefault));
    }

    #[test]
    fn a_release_out_is_offered_and_one_being_checked_is_waited_for() {
        let (mut page, mut fonts) = (SettingsPage::new(Language::English).unwrap(), Fonts::new());
        let release = Release { version: "9.0.0".into(), page: "https://bek.uz/r".into() };
        let out = updates::State::Available(release.clone());
        let about = About { updates: &out, default_browser: None };
        page.show(&Settings::default(), about).unwrap();
        page.draw(&mut Canvas::new(800, 1800), &mut fonts, false, 1.0);
        assert!(page.outline().join("\n").contains("Version 9.0.0 is out"));
        let at = middle(&page, "[data-control=updates]");
        let settings = Settings::default();
        assert_eq!(
            page.change_at(&mut fonts, at, (&settings, about)),
            Some(Change::GetUpdate(release))
        );
        let checking = About { updates: &updates::State::Checking, default_browser: None };
        assert_eq!(page.change_at(&mut fonts, at, (&settings, checking)), None);
    }
}
