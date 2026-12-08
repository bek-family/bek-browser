//! An app installed from the repository, on a thread of its own: its
//! package fetched, held to what the index lists of it (size, SHA-256,
//! publisher's signature, manifest), kept under its name, and compiled
//! into wasmtime's cache so that it opens at once.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use package::{Entry, Manifest};

use super::repository::{Repository, get};
use crate::apps::Waker;

/// The largest package fetched.
const MOST_PACKAGE: u64 = 64 << 20;

/// `entry` installed into `package` on a thread that wakes `waker` when
/// it is done: its manifest, or why it was not installed.
pub fn spawn(
    repository: Repository,
    entry: Entry,
    package: PathBuf,
    waker: Waker,
) -> Receiver<Result<Manifest, String>> {
    let (sender, receiver) = mpsc::channel();
    let started = std::thread::Builder::new().name("installer".to_owned()).spawn(move || {
        let _ = sender.send(install(&repository, &entry, &package));
        waker();
    });
    if let Err(error) = started {
        let (failed, coming) = mpsc::channel();
        let _ = failed.send(Err(error.to_string()));
        return coming;
    }
    receiver
}

fn install(repository: &Repository, entry: &Entry, package: &PathBuf) -> Result<Manifest, String> {
    let bytes = get(&repository.at(&entry.file), MOST_PACKAGE)?;
    let manifest = entry.check(&bytes)?;
    if let Some(folder) = package.parent() {
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    let part = package.with_extension("part");
    fs::write(&part, &bytes).map_err(|error| error.to_string())?;
    fs::rename(&part, package).map_err(|error| error.to_string())?;
    // Compiled now, so that it opens at once; a failure here is the app's
    // to say when it opens.
    if let Ok(engine) = crate::apps::engine() {
        let _ = apphost::compile(&engine, &bytes);
    }
    Ok(manifest)
}
