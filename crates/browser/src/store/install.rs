//! An app installed from the repository, on a thread of its own: its
//! package fetched, held to what the index lists of it (size, SHA-256,
//! publisher's signature, manifest), kept under its name, and compiled
//! into wasmtime's cache so that it opens at once.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};

use package::{Entry, Manifest};

use super::repository::{Repository, agent};
use crate::apps::{Waker, write_whole};

/// The largest package fetched.
const MOST_PACKAGE: u64 = 64 << 20;

/// How much of a package is read at a time, and how many parts of it the
/// window is woken to say.
const CHUNK: usize = 64 << 10;
const PARTS: u64 = 50;

/// An installation under way.
#[derive(Debug)]
pub struct Installation {
    /// What comes of it: the app's manifest, or why it was not installed.
    pub coming: Receiver<Result<Manifest, String>>,
    /// How much of its package came, and how large that is, in bytes.
    pub came: Arc<AtomicU64>,
    pub size: u64,
}

/// `entry` installed into `package` on a thread that wakes `waker` as its
/// package comes, and when it is done.
pub fn spawn(repository: Repository, entry: Entry, package: PathBuf, waker: Waker) -> Installation {
    let (sender, coming) = mpsc::channel();
    let (came, size) = (Arc::new(AtomicU64::new(0)), entry.size);
    let (told, failed) = (Arc::clone(&came), sender.clone());
    let started = std::thread::Builder::new().name("installer".to_owned()).spawn(move || {
        let installed = fetch(&repository.at(&entry.file), &entry, (&told, &waker))
            .and_then(|bytes| install(&bytes, &entry, &package));
        let _ = sender.send(installed);
        waker();
    });
    if let Err(error) = started {
        let _ = failed.send(Err(error.to_string()));
    }
    Installation { coming, came, size }
}

/// `entry`'s package at `url`, `came` told how much of it has come.
fn fetch(url: &str, entry: &Entry, (came, waker): (&AtomicU64, &Waker)) -> Result<Vec<u8>, String> {
    if entry.size > MOST_PACKAGE {
        return Err(format!("{} is larger than a package may be", entry.file));
    }
    let mut answer = agent().get(url).call().map_err(|error| format!("{url}: {error}"))?;
    let mut body = answer.body_mut().with_config().limit(entry.size + 1).reader();
    let mut bytes = Vec::with_capacity(entry.size as usize);
    let (mut chunk, mut told) = (vec![0; CHUNK], 0);
    loop {
        let read = body.read(&mut chunk).map_err(|error| format!("{url}: {error}"))?;
        if read == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk[..read]);
        let length = bytes.len() as u64;
        came.store(length, Ordering::Relaxed);
        if length * PARTS / entry.size.max(1) > told {
            told = length * PARTS / entry.size.max(1);
            waker();
        }
    }
}

/// The package in `bytes` kept, once it is the one `entry` lists.
fn install(bytes: &[u8], entry: &Entry, package: &Path) -> Result<Manifest, String> {
    let manifest = entry.check(bytes)?;
    write_whole(package, bytes).map_err(|error| error.to_string())?;
    // Compiled now, so that it opens at once; a failure here is the app's
    // to say when it opens.
    if let Ok(engine) = crate::apps::engine() {
        let _ = apphost::compile(&engine, bytes);
    }
    Ok(manifest)
}
