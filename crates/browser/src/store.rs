//! The store: the apps the repository offers, read from its signed index;
//! the apps installed, each held to what the index lists of it; what each
//! installed app may do. The same repository a phone reads, so that an
//! app is installed the same way on either.

mod install;
pub mod installed;
pub mod pictures;
pub mod repository;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use package::{Index, Manifest};

pub use self::install::Installation;
pub use self::installed::Installed;
use self::installed::Shelf;
use self::repository::{Read, Repository};
use crate::apps::{self, NETWORK, Waker};

/// What the store knows of the repository's index.
#[derive(Debug)]
pub enum Offer {
    /// No repository is named: the browser has no store yet.
    NotSetUp,
    Loading,
    Ready(Index),
    Failed(String),
}

/// An app's installation under way, or why it failed.
#[derive(Debug)]
pub enum Job {
    Installing(Installation),
    Failed(String),
}

/// The store of a window.
pub struct Store {
    repository: Option<Repository>,
    offer: Offer,
    coming: Option<Receiver<Result<Read, String>>>,
    /// Why the index shown is the one kept from before: the repository
    /// could not be reached.
    unreached: Option<String>,
    /// Whether the index is being read again by itself, which nobody asked
    /// for and is not said.
    quietly: bool,
    /// How much the installations under way had come when last looked at.
    came: u64,
    shelf: Shelf,
    jobs: HashMap<String, Job>,
    waker: Waker,
}

impl Store {
    /// The store of the desktop's repository, its index being fetched,
    /// and the apps installed.
    #[must_use]
    pub fn of_desktop(waker: Waker) -> Self {
        let shelf = Shelf::open(apps::data_folder());
        Self::new(Repository::of_desktop(), shelf, waker)
    }

    /// A store of no repository, whose installed apps are nowhere: what a
    /// test's window has.
    #[must_use]
    pub fn nowhere() -> Self {
        Self::new(None, Shelf::default(), Arc::new(|| {}))
    }

    pub(crate) fn new(repository: Option<Repository>, shelf: Shelf, waker: Waker) -> Self {
        let mut store = Self {
            repository,
            offer: Offer::NotSetUp,
            coming: None,
            unreached: None,
            quietly: false,
            came: 0,
            shelf,
            jobs: HashMap::new(),
            waker,
        };
        store.refresh();
        store
    }

    /// The index fetched again, as a person asked.
    pub fn refresh(&mut self) {
        self.read();
        self.quietly = false;
        // An index read before is shown until the new one comes.
        if self.coming.is_some() && !matches!(self.offer, Offer::Ready(_)) {
            self.offer = Offer::Loading;
        }
    }

    /// The index fetched again by itself, what is known of it kept as it is
    /// until it comes.
    pub fn read_quietly(&mut self) {
        self.read();
        self.quietly = true;
    }

    fn read(&mut self) {
        let Some(repository) = self.repository.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let waker = Arc::clone(&self.waker);
        let started = std::thread::Builder::new().name("store".to_owned()).spawn(move || {
            let _ = sender.send(repository.read());
            waker();
        });
        if started.is_ok() {
            self.coming = Some(receiver);
        }
    }

    /// What wakes the window when the index, or an installation, is done;
    /// the index fetched again, so that its fetch wakes it too.
    pub fn set_waker(&mut self, waker: Waker) {
        self.waker = waker;
        self.refresh();
    }

    /// The index and installations that have come, taken in: whether
    /// anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = self.poll_index();
        let names: Vec<String> = self.jobs.keys().cloned().collect();
        for name in names {
            changed |= self.poll_job(&name);
        }
        changed
    }

    #[must_use]
    pub fn offer(&self) -> &Offer {
        &self.offer
    }

    #[must_use]
    pub fn installed(&self) -> &[Installed] {
        self.shelf.all()
    }

    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Installed> {
        self.shelf.find(name)
    }

    #[must_use]
    pub fn repository(&self) -> Option<&Repository> {
        self.repository.as_ref()
    }

    /// Whether the index is being fetched, as a person asked or for the
    /// first time.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.coming.is_some() && !self.quietly
    }

    /// Whether the index is being fetched, whoever asked.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.coming.is_some()
    }

    /// Why the repository could not be reached, when it could not: the
    /// index, if there is one, is the one kept from before.
    #[must_use]
    pub fn unreached(&self) -> Option<&str> {
        self.unreached.as_deref()
    }

    /// The installations under way and those that failed.
    pub fn jobs(&self) -> impl Iterator<Item = (&str, &Job)> {
        self.jobs.iter().map(|(name, job)| (name.as_str(), job))
    }

    /// Whether more of the packages under way came since this was last
    /// asked.
    pub fn take_progress(&mut self) -> bool {
        let came = self.jobs.values().map(|job| match job {
            Job::Installing(installation) => installation.came.load(Ordering::Relaxed),
            Job::Failed(_) => 0,
        });
        let came = came.sum();
        std::mem::replace(&mut self.came, came) != came
    }

    /// What is happening to the installation of `name`, if anything.
    #[must_use]
    pub fn job(&self, name: &str) -> Option<&Job> {
        self.jobs.get(name)
    }

    /// The URI `name`'s package is opened from, when it is installed.
    #[must_use]
    pub fn source(&self, name: &str) -> Option<String> {
        self.shelf.source(name)
    }

    /// `name` installed (or updated) as the index lists it.
    pub fn install(&mut self, name: &str) {
        let (Some(repository), Offer::Ready(index)) = (&self.repository, &self.offer) else {
            return;
        };
        let Some(entry) = index.find(name).cloned() else {
            return;
        };
        let package = self.shelf.package(name);
        let job = install::spawn(repository.clone(), entry, package, Arc::clone(&self.waker));
        self.jobs.insert(name.to_owned(), Job::Installing(job));
    }

    /// `name` taken away, with what it kept.
    pub fn remove(&mut self, name: &str) {
        self.jobs.remove(name);
        if let Err(error) = self.shelf.remove(name) {
            eprintln!("bek-browser: {error}");
        }
    }

    /// `name` let do `need`, or no longer.
    pub fn allow(&mut self, name: &str, need: &str, on: bool) {
        if let Err(error) = self.shelf.allow(name, need, on) {
            eprintln!("bek-browser: {error}");
        }
    }

    fn poll_index(&mut self) -> bool {
        let Some(coming) = &self.coming else {
            return false;
        };
        (self.offer, self.unreached) = match coming.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok(read)) => (Offer::Ready(read.index), read.unreached),
            Ok(Err(error)) => (Offer::Failed(error.clone()), Some(error)),
            Err(TryRecvError::Disconnected) => {
                (Offer::Failed("the store stopped".to_owned()), None)
            }
        };
        self.coming = None;
        true
    }

    fn poll_job(&mut self, name: &str) -> bool {
        let Some(Job::Installing(installation)) = self.jobs.get(name) else {
            return false;
        };
        let manifest = match installation.coming.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err("the installer stopped".to_owned()),
        };
        match manifest.and_then(|manifest| self.keep(&manifest)) {
            Ok(()) => self.jobs.remove(name),
            Err(error) => self.jobs.insert(name.to_owned(), Job::Failed(error)),
        };
        true
    }

    /// An app installed kept on the shelf, what it was let do kept.
    fn keep(&mut self, manifest: &Manifest) -> Result<(), String> {
        let (_, language) = apps::locale();
        let needs = needs_of(manifest);
        let before = self.shelf.find(&manifest.name);
        let allowed = before.map_or_else(
            || needs.clone(),
            |before| needs.iter().filter(|need| before.allowed.contains(need)).cloned().collect(),
        );
        let app = Installed {
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            publisher: manifest.publisher.clone(),
            title: manifest.title(&language).to_owned(),
            about: manifest.about(&language).to_owned(),
            needs,
            allowed,
        };
        self.shelf.put(app).map_err(|error| error.to_string())
    }
}

/// What `manifest` says its app may do more than draw; to reach the sites
/// it names is one of them, `network`.
fn needs_of(manifest: &Manifest) -> Vec<String> {
    let mut needs = manifest.needs.clone();
    if !manifest.network.is_empty() && !manifest.needs(NETWORK) {
        needs.push(NETWORK.to_owned());
    }
    needs
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use package::{Entry, Key};

    use super::*;

    /// A repository of the counter, served over HTTP on this machine for
    /// the test: its address and key, as a file names them.
    fn served() -> String {
        serve(&TcpListener::bind("127.0.0.1:0").unwrap(), &Key::from_bytes(&[9; 32]))
    }

    /// The same, served by `listener` and signed by `key`.
    fn serve(listener: &TcpListener, key: &Key) -> String {
        let counter = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/apps/counter.wasm");
        let publisher = Key::from_bytes(&[7; 32]);
        let signed = package::sign(&std::fs::read(counter).unwrap(), &publisher).unwrap();
        let index = Index {
            apps: vec![Entry::of(&signed, "counter.wasm").unwrap()],
            system: None,
            front: None,
        };
        let (json, signature) = index.signed(key).unwrap();
        let files = [("/index.json", json), ("/index.sig", signature), ("/counter.wasm", signed)];
        let port = listener.local_addr().unwrap().port();
        let listener = listener.try_clone().unwrap();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let _ = BufReader::new(&stream).read_line(&mut line);
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                let path = path.split('?').next().unwrap_or_default().to_owned();
                let body = files.iter().find(|(file, _)| *file == path).map_or(&[][..], |f| &f.1);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body));
            }
        });
        let hex = hex(key.verifying_key().as_bytes());
        format!("url: http://127.0.0.1:{port}\nkey: {hex}\n")
    }

    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write as _;
        bytes.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
    }

    fn until(store: &mut Store, done: impl Fn(&Store) -> bool) {
        let started = Instant::now();
        while !done(store) {
            store.poll();
            assert!(started.elapsed() < Duration::from_secs(120), "the store did not answer");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn an_app_of_the_index_is_installed_let_do_less_and_removed() {
        let folder = std::env::temp_dir().join(format!("bek-store-{}", std::process::id()));
        let repository = Repository::parse(&served());
        let mut store = Store::new(repository, Shelf::open(folder.clone()), Arc::new(|| {}));
        until(&mut store, |store| matches!(store.offer(), Offer::Ready(_)));
        store.install("counter");
        until(&mut store, |store| store.job("counter").is_none());
        let kept = store.find("counter").expect("installed").clone();
        assert_eq!((kept.title.as_str(), kept.version.as_str()), ("Counter", "1"));
        let source = store.source("counter").unwrap();
        assert!(PathBuf::from(source.trim_start_matches("file://")).is_file());
        store.remove("counter");
        assert_eq!(store.installed(), []);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_app_that_names_sites_is_let_reach_them_until_the_person_says_no() {
        let folder = std::env::temp_dir().join(format!("bek-store-net-{}", std::process::id()));
        let mut store = Store::new(None, Shelf::open(folder.clone()), Arc::new(|| {}));
        let manifest = Manifest::parse(
            "name = 'weather'\nversion = '1'\nneeds = ['storage']\n\
             network = ['https://api.example.com']",
        )
        .unwrap();
        store.keep(&manifest).unwrap();
        assert_eq!(store.find("weather").unwrap().allowed, ["storage", NETWORK]);
        store.shelf.allow("weather", NETWORK, false).unwrap();
        store.keep(&manifest).unwrap();
        let kept = store.find("weather").unwrap();
        assert_eq!((kept.needs.len(), kept.allowed.len()), (2, 1));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_repository_not_reached_is_there_once_it_is_read_again_and_nothing_is_said_meanwhile() {
        let key = Key::from_bytes(&[5; 32]);
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let hex = hex(key.verifying_key().as_bytes());
        let repository = Repository::parse(&format!("url: http://127.0.0.1:{port}\nkey: {hex}\n"));
        let kept = repository.as_ref().unwrap().kept();
        let _ = std::fs::remove_dir_all(&kept);
        let mut store = Store::new(repository, Shelf::default(), Arc::new(|| {}));
        assert!(store.is_reading());
        until(&mut store, |store| store.unreached().is_some());
        serve(&TcpListener::bind(("127.0.0.1", port)).unwrap(), &key);
        store.read_quietly();
        assert!(store.is_busy() && !store.is_reading());
        assert!(matches!(store.offer(), Offer::Failed(_)), "until it comes");
        until(&mut store, |store| matches!(store.offer(), Offer::Ready(_)));
        assert_eq!(store.unreached(), None);
        let _ = std::fs::remove_dir_all(kept);
    }

    #[test]
    fn an_index_signed_by_another_key_is_refused() {
        let other = Key::from_bytes(&[3; 32]).verifying_key();
        let hex = hex(other.as_bytes());
        let served = served();
        let named = served.lines().map(|line| {
            if line.starts_with("key:") { format!("key: {hex}") } else { line.to_owned() }
        });
        let repository = Repository::parse(&named.collect::<Vec<_>>().join("\n"));
        assert!(repository.is_some());
        let folder = std::env::temp_dir().join(format!("bek-store-other-{}", std::process::id()));
        let mut store = Store::new(repository, Shelf::open(folder), Arc::new(|| {}));
        until(&mut store, |store| !matches!(store.offer(), Offer::Loading));
        assert!(matches!(store.offer(), Offer::Failed(why) if why.contains("not signed")));
    }
}
