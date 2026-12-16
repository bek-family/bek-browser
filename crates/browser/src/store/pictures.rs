//! The repository's pictures — icons, screenshots, banners — fetched as
//! the store shows them, a few at a time on threads of their own, each
//! held to the size and the SHA-256 the signed index lists; and kept in
//! the cache folder by that SHA-256, so that the next time they show at
//! once and without the network.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use apphost::StoreShown;
use package::Index;
use package::page::Picture;
use render::Bitmap;

use super::repository::{Repository, get};
use crate::apps::{self, Waker};

/// Pictures fetched at once.
const AT_ONCE: usize = 6;

/// A picture that came, read and made the size it is shown at; none when
/// it did not come, or was not the one listed.
pub type Came = (StoreShown, Option<Bitmap>);

/// What is to be fetched, which the threads take from.
#[derive(Default)]
struct Queue {
    waiting: Mutex<VecDeque<(StoreShown, Picture)>>,
    given: Condvar,
}

/// The repository's pictures.
pub struct Pictures {
    listed: HashMap<String, Picture>,
    queue: Arc<Queue>,
    came: Receiver<Came>,
}

impl Pictures {
    /// Those of `repository`, none listed yet; `waker` woken as each
    /// comes.
    #[must_use]
    pub fn new(repository: Option<&Repository>, waker: &Waker) -> Self {
        let (sender, came) = mpsc::channel();
        let queue = Arc::new(Queue::default());
        for _ in 0..repository.map_or(0, |_| AT_ONCE) {
            let worker = Worker {
                repository: repository.cloned(),
                queue: Arc::clone(&queue),
                sender: sender.clone(),
                waker: Arc::clone(waker),
            };
            let named = std::thread::Builder::new().name("store-pictures".to_owned());
            if let Err(error) = named.spawn(move || worker.run()) {
                eprintln!("bek-browser: {error}");
            }
        }
        Self { listed: HashMap::new(), queue, came }
    }

    /// The pictures `index` lists, the only ones fetched.
    pub fn list(&mut self, index: &Index) {
        let pages = index.apps.iter().filter_map(|entry| entry.page.as_ref());
        let of_pages = pages.flat_map(|page| page.icon.iter().chain(page.shots.values().flatten()));
        let banners = index.front.iter().flat_map(|front| &front.banners);
        let of_banners = banners.flat_map(|banner| banner.art.iter().chain([&banner.ground]));
        let all = of_pages.chain(of_banners);
        self.listed = all.map(|picture| (picture.file.clone(), picture.clone())).collect();
    }

    /// The picture `asked` for fetched; one the index does not list does
    /// not come.
    pub fn ask(&self, asked: StoreShown) {
        let Some(picture) = self.listed.get(&asked.file) else {
            return;
        };
        let mut waiting = self.queue.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.push_back((asked, picture.clone()));
        self.queue.given.notify_one();
    }

    /// Those come since this was last asked.
    #[must_use]
    pub fn take(&self) -> Vec<Came> {
        self.came.try_iter().collect()
    }

    /// Where the picture of `file` is kept, once it came.
    #[must_use]
    pub fn kept(&self, file: &str) -> Option<PathBuf> {
        self.listed.get(file).map(place).filter(|path| path.is_file())
    }
}

/// Where `picture` is kept in the cache folder.
fn place(picture: &Picture) -> PathBuf {
    apps::cache_folder().join("store").join(&picture.sha256)
}

/// A thread that fetches pictures, one after another, while the program
/// runs.
struct Worker {
    repository: Option<Repository>,
    queue: Arc<Queue>,
    sender: Sender<Came>,
    waker: Waker,
}

impl Worker {
    fn run(&self) {
        loop {
            let (asked, picture) = self.next();
            let bytes = self.fetch(&picture);
            if let Err(why) = &bytes {
                eprintln!("bek-browser: {}: {why}", asked.file);
            }
            let read = bytes.ok().and_then(|bytes| asked.read(&bytes));
            if self.sender.send((asked, read)).is_err() {
                return;
            }
            (self.waker)();
        }
    }

    fn next(&self) -> (StoreShown, Picture) {
        let mut waiting = self.queue.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(next) = waiting.pop_front() {
                return next;
            }
            waiting = self.queue.given.wait(waiting).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// `picture` from the cache folder, else from the repository, then
    /// kept there.
    fn fetch(&self, picture: &Picture) -> Result<Vec<u8>, String> {
        let path = place(picture);
        if let Some(kept) = fs::read(&path).ok().filter(|bytes| picture.is(bytes)) {
            return Ok(kept);
        }
        let repository = self.repository.as_ref().ok_or("no repository")?;
        let bytes = get(&repository.at(&picture.file), picture.size)?;
        if !picture.is(&bytes) {
            return Err("not the picture the index lists".to_owned());
        }
        if let Err(error) = apps::write_whole(&path, &bytes) {
            eprintln!("bek-browser: {}: {error}", path.display());
        }
        Ok(bytes)
    }
}
