//! An app's component fetched — a file of this computer, or a URL — and
//! compiled, on a thread of its own: compiling a large app (one carrying
//! Python) takes seconds the window must not wait. The compiled code is
//! kept in wasmtime's cache, so the app then starts at once. An address
//! that answers with a web page (a site's page about a `.wasm` file) is
//! said to be one, for its tab to show it.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver};

use apphost::Engine;

use super::Waker;
use crate::address;

/// The largest component fetched: larger than any app, smaller than what
/// would hurt the computer.
const MOST_BYTES: u64 = 64 << 20;
/// What every WebAssembly file starts with.
const MAGIC: &[u8] = b"\0asm";
/// The types a server says a web page is by.
const PAGES: [&str; 2] = ["text/html", "application/xhtml+xml"];

/// What an app's address answered with.
#[derive(Debug)]
pub enum Loaded {
    /// Its component, compiled.
    Component(Vec<u8>),
    /// A web page, not an app.
    Page,
}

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
/// wakes `waker` when it is done; the component (or the web page it is),
/// or why it is not there.
pub fn spawn(uri: String, waker: Waker) -> Receiver<Result<Loaded, String>> {
    let (sender, receiver) = mpsc::channel();
    let started = std::thread::Builder::new().name("app-loader".to_owned()).spawn(move || {
        let loaded = fetch(&uri).and_then(|loaded| {
            if let Loaded::Component(bytes) = &loaded {
                apphost::compile(&engine()?, bytes).map_err(|error| error.to_string())?;
            }
            Ok(loaded)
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

/// `component`, which the program carries in itself, compiled on a thread
/// of its own, as [`spawn`] does.
pub fn carried(component: &'static [u8], waker: Waker) -> Receiver<Result<Loaded, String>> {
    let (sender, receiver) = mpsc::channel();
    let failed = sender.clone();
    let started = std::thread::Builder::new().name("app-loader".to_owned()).spawn(move || {
        let compiled = engine().and_then(|engine| {
            apphost::compile(&engine, component).map_err(|error| error.to_string())
        });
        let _ = sender.send(compiled.map(|()| Loaded::Component(component.to_vec())));
        waker();
    });
    if let Err(error) = started {
        let _ = failed.send(Err(error.to_string()));
    }
    receiver
}

/// What is at `uri`: a file's bytes, or what a server answers, which is a
/// component or a web page.
fn fetch(uri: &str) -> Result<Loaded, String> {
    let bytes = if let Some(path) = uri.strip_prefix("file://") {
        let path = PathBuf::from(address::decoded(path));
        std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?
    } else {
        let mut answer = ureq::get(uri).call().map_err(|error| error.to_string())?;
        let kind = answer.body().mime_type().unwrap_or_default().to_ascii_lowercase();
        if PAGES.contains(&kind.as_str()) {
            return Ok(Loaded::Page);
        }
        let body = answer.body_mut().with_config().limit(MOST_BYTES).read_to_vec();
        body.map_err(|error| error.to_string())?
    };
    if !bytes.starts_with(MAGIC) {
        return Err(format!("{uri} is not a WebAssembly app"));
    }
    Ok(Loaded::Component(bytes))
}
