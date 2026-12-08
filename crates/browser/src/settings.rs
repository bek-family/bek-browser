//! The browser's settings, as its settings page sets them and
//! `settings.json` in its config folder keeps them: what searches, light or
//! dark, its language, what a start opens, whether trackers are blocked.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::language::Language;
use crate::store::repository::config_folder;

/// What the address field searches with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Search {
    #[default]
    DuckDuckGo,
    Google,
    Bing,
    Yandex,
}

impl Search {
    pub const ALL: [Search; 4] = [Search::DuckDuckGo, Search::Google, Search::Bing, Search::Yandex];

    /// Where a search goes; the words follow, encoded.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Search::DuckDuckGo => "https://duckduckgo.com/?q=",
            Search::Google => "https://www.google.com/search?q=",
            Search::Bing => "https://www.bing.com/search?q=",
            Search::Yandex => "https://yandex.com/search/?text=",
        }
    }

    /// Its name in the settings' markup.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Search::DuckDuckGo => "duckduckgo",
            Search::Google => "google",
            Search::Bing => "bing",
            Search::Yandex => "yandex",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|search| search.name() == name)
    }
}

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// The desktop's, as it changes.
    #[default]
    System,
    Light,
    Dark,
}

impl Look {
    pub const ALL: [Look; 3] = [Look::System, Look::Light, Look::Dark];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Look::System => "system",
            Look::Light => "light",
            Look::Dark => "dark",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|look| look.name() == name)
    }
}

/// What a start opens when no address is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnStart {
    /// The tabs left open last time.
    #[default]
    Last,
    /// The start page.
    Start,
}

/// The settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub search: Search,
    pub look: Look,
    /// The browser's language (`en`, `uz`, `ru`); `None`: the desktop's.
    pub language: Option<String>,
    pub on_start: OnStart,
    pub block_trackers: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search: Search::default(),
            look: Look::default(),
            language: None,
            on_start: OnStart::default(),
            block_trackers: true,
        }
    }
}

impl Settings {
    /// The settings kept; the defaults when none are, or they cannot be
    /// read.
    #[must_use]
    pub fn load() -> Self {
        Self::read(&file())
    }

    fn read(file: &PathBuf) -> Self {
        fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
    }

    /// The settings kept.
    pub fn save(&self) {
        self.write(&file());
    }

    fn write(&self, file: &PathBuf) {
        let written =
            serde_json::to_vec_pretty(self).map_err(std::io::Error::other).and_then(|json| {
                if let Some(folder) = file.parent() {
                    fs::create_dir_all(folder)?;
                }
                let part = file.with_extension("part");
                fs::write(&part, json)?;
                fs::rename(part, file)
            });
        if let Err(error) = written {
            eprintln!("bek-browser: {}: {error}", file.display());
        }
    }

    /// The language the browser speaks: the one chosen, else the
    /// desktop's.
    #[must_use]
    pub fn speaks(&self) -> Language {
        Language::of(&self.language.clone().unwrap_or_else(|| crate::apps::locale().1))
    }
}

fn file() -> PathBuf {
    config_folder().join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_back_as_kept_and_unknown_or_none_are_the_defaults() {
        let file = std::env::temp_dir().join(format!("bek-settings-{}.json", std::process::id()));
        assert_eq!(Settings::read(&file), Settings::default());
        let set = Settings {
            search: Search::Yandex,
            look: Look::Dark,
            language: Some("uz".into()),
            on_start: OnStart::Start,
            block_trackers: false,
        };
        set.write(&file);
        assert_eq!(Settings::read(&file), set);
        fs::write(&file, r#"{"search":"google"}"#).unwrap();
        assert_eq!(Settings::read(&file).search, Search::Google);
        assert!(Settings::read(&file).block_trackers, "what it does not say is the default");
        let _ = fs::remove_file(file);
    }

    #[test]
    fn each_search_and_look_is_found_by_its_name() {
        for search in Search::ALL {
            assert_eq!(Search::named(search.name()), Some(search));
        }
        assert_eq!(Look::named("dark"), Some(Look::Dark));
        assert!(Search::prefix(Search::Yandex).contains("text="));
    }
}
