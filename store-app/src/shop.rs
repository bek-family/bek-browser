//! The store as the device last told of it: the apps its repository
//! lists, each with its page and what is happening to it; the front; and
//! what the store is doing.

use std::cmp::Ordering;
use std::collections::HashMap;

use bek_sdk::bek::phone::store::{self, Activity, Banner, DeviceKind, Listing, Page, Shelf, Stage};

/// What kinds of apps there are, as the repository names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Productivity,
    Tools,
    Media,
    Communication,
}

impl Category {
    pub const ALL: [Self; 4] = [Self::Productivity, Self::Tools, Self::Media, Self::Communication];

    /// Its name in the repository, and its word's key after `category-`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Productivity => "productivity",
            Self::Tools => "tools",
            Self::Media => "media",
            Self::Communication => "communication",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.name() == name)
    }

    #[must_use]
    pub fn icon(self) -> &'static str {
        match self {
            Self::Productivity => "task_alt",
            Self::Tools => "widgets",
            Self::Media => "play_circle",
            Self::Communication => "forum",
        }
    }
}

/// Where an app is between not being here and being ready to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Absent,
    /// Installed, and the repository has it newer.
    Old,
    Ready,
    /// Its package on its way, in percent.
    Fetching(u8),
    Installing,
    Failed(String),
}

/// An app the repository lists, or one installed that it does not.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub listing: Listing,
    pub page: Option<Page>,
    pub state: State,
    /// What it is let do, when it is installed.
    pub allowed: Vec<String>,
}

impl App {
    #[must_use]
    pub fn is_installed(&self) -> bool {
        self.listing.installed.is_some()
    }

    #[must_use]
    pub fn category(&self) -> Option<Category> {
        Category::named(&self.page.as_ref()?.category)
    }

    /// Whether what it does, only a Bek phone can, and this is none.
    #[must_use]
    pub fn is_elsewhere(&self, device: DeviceKind) -> bool {
        device != DeviceKind::BekPhone && self.page.as_ref().is_some_and(|page| page.bek_phone)
    }

    /// What it may do more than draw: its needs, and the network when it
    /// names sites.
    #[must_use]
    pub fn needs(&self) -> Vec<String> {
        const NETWORK: &str = "network";
        let mut needs = self.listing.needs.clone();
        if !self.listing.network.is_empty() && !needs.iter().any(|need| need == NETWORK) {
            needs.push(NETWORK.to_owned());
        }
        needs
    }

    /// Whether `words`, small letters, are in its names or in what it is
    /// about; when they are more than a few letters, in all it says.
    fn has(&self, words: &str) -> bool {
        const FEW: usize = 4;
        let listing = &self.listing;
        let names = [listing.title.as_str(), &listing.name, &listing.about];
        let whole = self.page.as_ref().map(|page| page.description.as_str());
        let whole = whole.filter(|_| words.chars().count() >= FEW);
        names.into_iter().chain(whole).any(|text| plain(text).contains(words))
    }
}

/// The store.
#[derive(Clone, Debug, PartialEq)]
pub struct Shop {
    pub apps: Vec<App>,
    pub banners: Vec<Banner>,
    pub shelves: Vec<Shelf>,
    /// Whether the repository is being read.
    pub reading: bool,
    /// Why it could not be.
    pub failure: Option<String>,
    pub device: DeviceKind,
}

impl Shop {
    /// The store as the device tells of it now.
    #[must_use]
    pub fn read() -> Self {
        let stages: HashMap<String, Stage> =
            store::jobs().into_iter().map(|job| (job.name, job.stage)).collect();
        let app = |listing: Listing| {
            let state = state(&listing, stages.get(&listing.name));
            let allowed = store::allowed(&listing.name);
            App { page: store::page_of(&listing.name), listing, state, allowed }
        };
        Self {
            apps: store::listings().into_iter().map(app).collect(),
            banners: store::banners(),
            shelves: store::shelves(),
            reading: matches!(store::doing(), Activity::Reading),
            failure: store::failure(),
            device: store::device(),
        }
    }

    /// Whether what the repository lists is known: an app installed that it
    /// does not list has no size to say.
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.apps.iter().any(|app| app.listing.size > 0)
    }

    #[must_use]
    pub fn find(&self, name: &str) -> Option<&App> {
        self.apps.iter().find(|app| app.listing.name == name)
    }

    /// The apps of `category`, or all, those that work here first.
    #[must_use]
    pub fn of(&self, category: Option<Category>) -> Vec<&App> {
        let fits = |app: &&App| category.is_none() || app.category() == category;
        let mut apps: Vec<&App> = self.apps.iter().filter(fits).collect();
        apps.sort_by_key(|app| app.is_elsewhere(self.device));
        apps
    }

    /// The apps found for what a person typed, those so named first.
    #[must_use]
    pub fn search(&self, typed: &str) -> Vec<&App> {
        let words = plain(typed.trim());
        let mut found: Vec<&App> = self.apps.iter().filter(|app| app.has(&words)).collect();
        let named = |app: &App| plain(&app.listing.title).starts_with(&words);
        found.sort_by(|one, other| match (named(one), named(other)) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => Ordering::Equal,
        });
        found
    }

    #[must_use]
    pub fn installed(&self) -> Vec<&App> {
        self.apps.iter().filter(|app| app.is_installed()).collect()
    }

    /// The apps installed that the repository has newer.
    #[must_use]
    pub fn old(&self) -> Vec<&App> {
        let old = |app: &&App| app.is_installed() && is_old(&app.listing);
        self.apps.iter().filter(old).collect()
    }
}

/// Where `listing`'s app is, at `stage` of its installation if one is
/// under way.
fn state(listing: &Listing, stage: Option<&Stage>) -> State {
    match stage {
        Some(Stage::Fetching(percent)) => State::Fetching(*percent),
        Some(Stage::Installing) => State::Installing,
        Some(Stage::Failed(why)) => State::Failed(why.clone()),
        None if listing.installed.is_none() => State::Absent,
        None if is_old(listing) => State::Old,
        None => State::Ready,
    }
}

/// Whether the repository has `listing`'s app newer than it is installed.
fn is_old(listing: &Listing) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    let installed = listing.installed.as_ref();
    installed.is_some_and(|installed| numbers(&listing.version) > numbers(installed))
}

/// `text` as it is searched: small letters, without the marks an
/// apostrophe is typed as in many ways.
fn plain(text: &str) -> String {
    let marks = ['ʻ', 'ʼ', '\'', '’', '‘', '`'];
    text.chars().filter(|letter| !marks.contains(letter)).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, (version, installed): (&str, Option<&str>)) -> App {
        let listing = Listing {
            name: name.to_owned(),
            title: name.to_owned(),
            about: "Qoʻshiqlarni tinglash".to_owned(),
            version: version.to_owned(),
            installed: installed.map(str::to_owned),
            needs: vec!["storage".to_owned()],
            network: vec!["https://example.com".to_owned()],
            size: 1,
        };
        let state = state(&listing, None);
        App { listing, page: None, state, allowed: Vec::new() }
    }

    fn shop(apps: Vec<App>) -> Shop {
        let (banners, shelves) = (Vec::new(), Vec::new());
        let device = DeviceKind::Desktop;
        Shop { apps, banners, shelves, reading: false, failure: None, device }
    }

    #[test]
    fn an_app_is_old_by_its_numbers_not_its_letters() {
        assert_eq!(app("a", ("0.10.0", Some("0.9.1"))).state, State::Old);
        assert_eq!(app("a", ("0.9.1", Some("0.9.1"))).state, State::Ready);
        assert_eq!(app("a", ("1", None)).state, State::Absent);
        let shop = shop(vec![app("a", ("2", Some("1"))), app("b", ("2", Some("2")))]);
        assert_eq!((shop.installed().len(), shop.old().len()), (2, 1));
    }

    #[test]
    fn a_search_finds_names_first_and_words_however_their_mark_is_typed() {
        let shop = shop(vec![app("Musiqa", ("1", None)), app("Qoʻshiq", ("1", None))]);
        let found = shop.search(" qo'shiq ");
        let names: Vec<&str> = found.iter().map(|app| app.listing.name.as_str()).collect();
        assert_eq!(names, ["Qoʻshiq", "Musiqa"]);
        assert_eq!(shop.search("notes").len(), 0);
    }

    #[test]
    fn apps_installed_alone_are_not_the_repository() {
        let mut installed = app("notes", ("1", Some("1")));
        installed.listing.size = 0;
        assert!(!shop(vec![installed.clone()]).is_known());
        assert!(shop(vec![installed, app("music", ("1", None))]).is_known());
    }

    #[test]
    fn to_name_sites_is_to_need_the_network_once() {
        let mut app = app("a", ("1", None));
        assert_eq!(app.needs(), ["storage", "network"]);
        app.listing.needs.push("network".to_owned());
        assert_eq!(app.needs(), ["storage", "network"]);
    }
}
