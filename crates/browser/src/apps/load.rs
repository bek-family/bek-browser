//! An app's component fetched — a file of this computer, or a URL — and
//! compiled, on a thread of its own: compiling a large app (one carrying
//! Python) takes seconds the window must not wait. The compiled code is
//! kept in wasmtime's cache, so the app then starts at once.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver};

use apphost::Engine;

use super::Waker;
use crate::address;

/// The largest component fetched: larger than any app, smaller than what
/// would hurt the computer.
const MOST_BYTES: u64 = 64 << 20;

/// The engine every app runs on, made once; its cache in the user's cache
/// folder.
///
/// # Errors
///
/// When wasmtime cannot be made to run.
pub fn engine() -> Result<Engine, String> {
    static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let cache = super::desk::cache_folder().join("wasmtime");
            apphost::engine(Some(&cache)).map_err(|error| error.to_string())
        })
        .clone()
}

/// `uri`'s component fetched and compiled on a thread of its own, which
/// wakes `waker` when it is done; the component, or why it is not there.
pub fn spawn(uri: String, waker: Waker) -> Receiver<Result<Vec<u8>, String>> {
    let (sender, receiver) = mpsc::channel();
    let started = std::thread::Builder::new().name("app-loader".to_owned()).spawn(move || {
        let loaded = fetch(&uri).and_then(|bytes| {
            apphost::compile(&engine()?, &bytes).map_err(|error| error.to_string())?;
            Ok(bytes)
        });
        let _ = sender.send(loaded);
        waker();
    });
    if let Err(error) = started {
        let (failed, coming) = mpsc::channel();
        let _ = failed.send(Err(error.to_string()));
        return coming;
    }
    receiver
}

/// The bytes at `uri`: a file's, or what a server answers.
fn fetch(uri: &str) -> Result<Vec<u8>, String> {
    if let Some(path) = uri.strip_prefix("file://") {
        let path = PathBuf::from(address::decoded(path));
        return std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()));
    }
    let mut answer = ureq::get(uri).call().map_err(|error| error.to_string())?;
    answer.body_mut().with_config().limit(MOST_BYTES).read_to_vec().map_err(|e| e.to_string())
}
