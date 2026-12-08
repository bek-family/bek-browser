//! The settings page (`bek://settings`): each setting a group of choices —
//! what searches, light or dark, the language, what a start opens — and
//! the privacy ones: blocking trackers, clearing history and site data. A
//! page of Bek's engine (`ui/settings.html`), drawn by the browser.

use render::{Canvas, Fonts};

use crate::input::Cursor;
use crate::language::Language;
use crate::settings::{Look, OnStart, Search, Settings};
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

    /// The page made to show `settings`.
    ///
    /// # Errors
    ///
    /// Never in practice: attributes' changes.
    pub fn show(&mut self, settings: &Settings) -> Result<(), Error> {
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
        let version = self.view.find("version")?;
        self.view.write(version, env!("CARGO_PKG_VERSION"))?;
        Ok(())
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

    /// What a click at a place changes, `settings` being what they are.
    pub fn change_at(
        &mut self,
        fonts: &mut Fonts,
        at: (f32, f32),
        settings: &Settings,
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
            _ => return None,
        })
    }

    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        self.view.hover(fonts, at)
    }

    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        self.view.press(fonts, at);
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

    #[test]
    fn the_page_shows_the_settings_and_a_click_on_a_choice_changes_it() {
        let (mut page, mut fonts) = (SettingsPage::new(Language::English).unwrap(), Fonts::new());
        let settings = Settings { search: Search::Google, ..Settings::default() };
        page.show(&settings).unwrap();
        let mut canvas = Canvas::new(800, 1600);
        page.draw(&mut canvas, &mut fonts, false, 1.0);
        let choices = page.view.document.query_all(page::dom::ROOT, ".choice");
        let yandex = page.view.on_screen(choices[3]).unwrap();
        let at = (yandex.x + 40.0, yandex.y + yandex.height / 2.0);
        assert_eq!(page.change_at(&mut fonts, at, &settings), Some(Change::Search(Search::Yandex)));
        let block = page.view.on_screen(page.view.find("block").unwrap()).unwrap();
        let at = (block.x - 200.0, block.y + block.height / 2.0);
        assert_eq!(page.change_at(&mut fonts, at, &settings), Some(Change::BlockTrackers(false)));
        assert!(page.outline().join("\n").contains("Search with"));
    }
}
