//! The Bek Store's side of its window: the store shown to the Store app
//! (`store-app/`, carried in this crate as its component) through the
//! phone's `store`, and what the app asks of it done — an app installed
//! and put among the computer's, updated, taken away, let do less; the
//! repository's pictures fetched. What only the platform can do is left
//! to its window, as [`StoreEffect`]s.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use apphost::{Activity, DeviceKind, Listed, Stage, StoreAsk, StoreJob, StoreView};

use crate::apps::{AppTab, Waker};
use crate::desktop::{Desktop, Launcher};
use crate::language::Language;
use crate::store::pictures::Pictures;
use crate::store::{Installed, Job, Offer, Store};

/// How long until a repository that could not be reached is tried again:
/// the network may have come back.
const RETRY: Duration = Duration::from_secs(3);
/// How long an index read is good for while the store stays open.
const AGED: Duration = Duration::from_mins(10);

/// Where the store runs, which says what it does with an app it installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A computer: an app installed is put among the desktop's.
    Desktop,
    /// A phone of another system: an app is put on its home screen when
    /// the person asks.
    Phone,
}

/// What the store asked of the platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreEffect {
    /// The installed app of this name opened, in a window of its own.
    Open(String),
    /// An app put on the phone's home screen.
    AddToHome(Launcher),
    /// An `https` address opened in the system's browser.
    Browse(String),
}

/// The store behind the Store app.
pub struct StoreSide {
    store: Store,
    pictures: Pictures,
    desktop: Desktop,
    place: Place,
    language: Language,
    /// The versions installed when last looked at, by the apps' names: a
    /// new one's app is put among the desktop's.
    known: HashMap<String, String>,
    effects: Vec<StoreEffect>,
    /// Whether the app is to be shown the store again.
    stale: bool,
    /// When the repository was last read, or tried.
    read: Instant,
}

impl StoreSide {
    /// The store of this device, its index being fetched.
    #[must_use]
    pub fn new(place: Place, language: Language, waker: &Waker) -> Self {
        let desktop = match place {
            Place::Desktop => Desktop::of_this_computer(),
            Place::Phone => Desktop::default(),
        };
        let store = Store::of_desktop(Arc::clone(waker));
        Self::of(store, desktop, (place, language), waker)
    }

    fn of(
        store: Store,
        desktop: Desktop,
        (place, language): (Place, Language),
        waker: &Waker,
    ) -> Self {
        let pictures = Pictures::new(store.repository(), waker);
        let known = versions(&store);
        let (effects, stale) = (Vec::new(), true);
        let read = Instant::now();
        Self { store, pictures, desktop, place, language, known, effects, stale, read }
    }

    /// The repository read again by itself, when it could not be reached
    /// and its time to be tried again has come, or what was read is old.
    fn watch(&mut self) {
        let due = if self.store.unreached().is_some() { RETRY } else { AGED };
        if !self.store.is_busy() && self.read.elapsed() >= due {
            self.store.read_quietly();
            self.read = Instant::now();
        }
    }

    /// When the store is to be followed again though nothing happens: to
    /// try a repository not reached.
    #[must_use]
    pub fn next_wake(&self) -> Option<Instant> {
        let waits = self.store.unreached().is_some() && !self.store.is_busy();
        waits.then(|| self.read + RETRY)
    }

    /// The window in front again: a repository not reached tried at once.
    pub fn came_back(&mut self) {
        if self.store.unreached().is_some() && !self.store.is_busy() {
            self.store.read_quietly();
            self.read = Instant::now();
        }
    }

    /// The store and its app brought together: what came taken in, what
    /// the app asked done, and the app shown the store when it changed.
    pub fn follow(&mut self, app: &mut AppTab) {
        if self.store.poll() {
            if let Offer::Ready(index) = self.store.offer() {
                self.pictures.list(index);
                app.retry_store_pictures();
            }
            self.settle();
            self.stale = true;
            self.read = Instant::now();
        }
        self.watch();
        self.stale |= self.store.take_progress();
        for (asked, picture) in self.pictures.take() {
            app.give_store_picture(&asked, picture);
        }
        for ask in app.take_store_asks() {
            self.answer(ask);
        }
        if std::mem::take(&mut self.stale) && !app.set_store(self.view()) {
            // Not running yet: shown once it is.
            self.stale = true;
        }
    }

    /// What was asked of the platform since this was last asked.
    pub fn take_effects(&mut self) -> Vec<StoreEffect> {
        std::mem::take(&mut self.effects)
    }

    /// The index read again.
    pub fn refresh(&mut self) {
        self.store.refresh();
        self.stale = true;
    }

    fn answer(&mut self, ask: StoreAsk) {
        match ask {
            StoreAsk::Picture(asked) => return self.pictures.ask(asked),
            StoreAsk::Refresh => self.store.refresh(),
            StoreAsk::Install(name) => self.store.install(&name),
            StoreAsk::Uninstall(name) => {
                self.store.remove(&name);
                self.settle();
            }
            StoreAsk::Allow { name, need, on } => self.store.allow(&name, &need, on),
            StoreAsk::Open(name) if self.store.find(&name).is_some() => {
                self.effects.push(StoreEffect::Open(name));
            }
            StoreAsk::AddToHome(name) => {
                let launcher = self.store.find(&name).map(|kept| self.launcher(kept));
                self.effects.extend(launcher.map(StoreEffect::AddToHome));
            }
            StoreAsk::Browse(address) => self.effects.push(StoreEffect::Browse(address)),
            StoreAsk::Open(_) => {}
        }
        self.stale = true;
    }

    /// The desktop's entries made as what is installed now: one for each
    /// app newly installed, or updated; none for one taken away.
    fn settle(&mut self) {
        let now = versions(&self.store);
        if self.place == Place::Desktop {
            for kept in self.store.installed() {
                if self.known.get(&kept.name) != Some(&kept.version) {
                    said(self.desktop.add(&self.launcher(kept)));
                }
            }
            for gone in self.known.keys().filter(|name| !now.contains_key(*name)) {
                said(self.desktop.remove(gone));
            }
        }
        self.known = now;
    }

    /// `kept` as the desktop, or the phone's home screen, shows it: with
    /// its icon in the store, when it has one that came.
    fn launcher(&self, kept: &Installed) -> Launcher {
        let page = self.entry_page(&kept.name);
        let icon = page.and_then(|page| page.icon.as_ref());
        Launcher {
            target: kept.name.clone(),
            name: kept.name.clone(),
            title: kept.title.clone(),
            about: kept.about.clone(),
            picture: icon.and_then(|icon| self.pictures.kept(&icon.file)),
        }
    }

    fn entry_page(&self, name: &str) -> Option<&package::page::Page> {
        match self.store.offer() {
            Offer::Ready(index) => index.find(name)?.page.as_ref(),
            _ => None,
        }
    }

    /// The store as the app is shown it.
    fn view(&self) -> StoreView {
        let language = self.language.code();
        let mut view = match self.store.offer() {
            Offer::Ready(index) => StoreView::of_index(index, language),
            _ => StoreView::default(),
        };
        view.activity = match self.store.offer() {
            _ if self.store.is_reading() => Activity::Reading,
            _ => Activity::Idle,
        };
        view.failure = self.store.unreached().map(str::to_owned);
        view.device = match self.place {
            Place::Desktop => DeviceKind::Desktop,
            Place::Phone => DeviceKind::Phone,
        };
        for kept in self.store.installed() {
            show_installed(&mut view, kept);
        }
        view.jobs = self.store.jobs().map(|(name, job)| shown_job(name, job)).collect();
        view
    }
}

/// `kept` shown as installed: the one listed, or one the repository does
/// not list any more.
fn show_installed(view: &mut StoreView, kept: &Installed) {
    view.allowed.insert(kept.name.clone(), kept.allowed.clone());
    let installed = Some(kept.version.clone());
    if let Some(listed) = view.listings.iter_mut().find(|listed| listed.name == kept.name) {
        listed.installed = installed;
        return;
    }
    view.listings.push(Listed {
        name: kept.name.clone(),
        title: kept.title.clone(),
        about: kept.about.clone(),
        version: kept.version.clone(),
        installed,
        needs: kept.needs.clone(),
        ..Listed::default()
    });
}

fn shown_job(name: &str, job: &Job) -> StoreJob {
    let stage = match job {
        Job::Failed(why) => Stage::Failed(why.clone()),
        Job::Installing(installation) => match installation.came.load(Ordering::Relaxed) {
            came if came >= installation.size => Stage::Installing,
            came => Stage::Fetching((came * 100 / installation.size.max(1)) as u8),
        },
    };
    StoreJob { name: name.to_owned(), stage }
}

fn versions(store: &Store) -> HashMap<String, String> {
    let installed = store.installed().iter();
    installed.map(|kept| (kept.name.clone(), kept.version.clone())).collect()
}

/// What went wrong with the desktop's entries said.
fn said(done: std::io::Result<()>) {
    if let Err(error) = done {
        eprintln!("bek-browser: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicU64;
    use std::sync::mpsc;

    use super::*;
    use crate::store::Installation;
    use crate::store::installed::Shelf;
    use crate::store::repository::Repository;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("bek-side-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn notes(version: &str) -> Installed {
        Installed {
            name: "notes".into(),
            version: version.into(),
            publisher: "bek".into(),
            title: "Notes".into(),
            about: "Write notes".into(),
            needs: vec!["storage".into()],
            allowed: vec!["storage".into()],
        }
    }

    /// The store of no repository, its apps kept in `folder`.
    fn side(folder: &Path, place: Place) -> StoreSide {
        let waker: Waker = Arc::new(|| {});
        let store = Store::new(None, Shelf::open(folder.to_path_buf()), Arc::clone(&waker));
        let desktop = Desktop::in_folder(folder, "bek-store");
        StoreSide::of(store, desktop, (place, Language::English), &waker)
    }

    #[test]
    fn an_app_newly_installed_is_among_the_desktops_until_it_is_removed() {
        let folder = folder("entry");
        let mut side = side(&folder, Place::Desktop);
        Shelf::open(folder.clone()).put(notes("1")).unwrap();
        side.store = Store::new(None, Shelf::open(folder.clone()), Arc::new(|| {}));
        side.settle();
        assert!(side.desktop.has("notes"));
        let view = side.view();
        assert_eq!(view.listings[0].installed.as_deref(), Some("1"), "though no repository has it");
        side.answer(StoreAsk::Uninstall("notes".into()));
        assert!(!side.desktop.has("notes"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_phone_is_asked_to_put_an_app_on_its_home_screen_and_to_open_only_one_installed() {
        let folder = folder("phone");
        Shelf::open(folder.clone()).put(notes("1")).unwrap();
        let mut side = side(&folder, Place::Phone);
        for ask in [
            StoreAsk::Open("music".into()),
            StoreAsk::Open("notes".into()),
            StoreAsk::AddToHome("notes".into()),
        ] {
            side.answer(ask);
        }
        let effects = side.take_effects();
        assert_eq!(effects[0], StoreEffect::Open("notes".into()));
        assert!(matches!(&effects[1], StoreEffect::AddToHome(app) if app.title == "Notes"));
        assert_eq!(effects.len(), 2);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_repository_not_reached_is_tried_again_in_a_moment_and_at_once_when_the_person_is_back() {
        let folder = folder("retry");
        let mut side = side(&folder, Place::Phone);
        assert_eq!(side.next_wake(), None, "nothing to wait for");
        // A port nothing listens on.
        let key = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
        let repository = Repository::parse(&format!("url: http://127.0.0.1:1\nkey: {key}\n"));
        side.store = Store::new(repository, Shelf::open(folder.clone()), Arc::new(|| {}));
        while !side.store.poll() {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(side.next_wake(), Some(side.read + RETRY));
        side.watch();
        assert!(!side.store.is_busy(), "not yet");
        side.came_back();
        assert!(side.store.is_busy());
        assert_eq!(side.view().activity, Activity::Idle, "nobody asked, so nothing is said");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_installation_is_told_by_how_much_of_its_package_came() {
        let (_sender, coming) = mpsc::channel();
        let came = Arc::new(AtomicU64::new(50));
        let installation = Installation { coming, came: Arc::clone(&came), size: 200 };
        let job = Job::Installing(installation);
        assert!(matches!(shown_job("notes", &job).stage, Stage::Fetching(25)));
        came.store(200, Ordering::Relaxed);
        assert!(matches!(shown_job("notes", &job).stage, Stage::Installing));
    }
}
