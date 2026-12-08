//! What `cargo xtask try --serve` serves, in `target/serve`: the test
//! pages (`pages/`), the test apps (`apps/`), and a store's repository of
//! the test apps (`repository/`) — each packed with a publisher's
//! signature, listed in an index the repository's key signs — and the
//! file that names the repository to the browser; and a newer release, as
//! GitHub tells of it (`updates/latest.json`).

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use package::{Entry, Index, Key};

use crate::{Result, root};

/// The test repository's key and the test apps' publisher's: keys of the
/// tests' own, no secret, the same in every run.
const REPOSITORY: [u8; 32] = *b"bek-browser's test repository...";
const PUBLISHER: [u8; 32] = *b"bek-browser's test publisher....";

/// `target/serve` made, for a server at `address`: the folder, and the
/// file naming its repository.
pub fn prepare(address: &str) -> Result<(PathBuf, PathBuf)> {
    let served = root().join("target/serve");
    let _ = fs::remove_dir_all(&served);
    for folder in ["pages", "apps"] {
        copy(&root().join("tests").join(folder), &served.join(folder))?;
    }
    let repository = served.join("repository");
    fs::create_dir_all(&repository)?;
    let (publisher, key) = (Key::from_bytes(&PUBLISHER), Key::from_bytes(&REPOSITORY));
    let mut index = Index::default();
    for app in fs::read_dir(root().join("tests/apps"))?.flatten() {
        let path = app.path();
        if path.extension().is_none_or(|extension| extension != "wasm") {
            continue;
        }
        let signed = package::sign(&fs::read(&path)?, &publisher)?;
        let file =
            path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        index.apps.push(Entry::of(&signed, &file)?);
        fs::write(repository.join(&file), signed)?;
    }
    let (json, signature) = index.signed(&key)?;
    fs::write(repository.join("index.json"), json)?;
    fs::write(repository.join("index.sig"), signature)?;
    let named = served.join("repository.conf");
    let hex = key.verifying_key().as_bytes().iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    fs::write(&named, format!("url: {address}/repository\nkey: {hex}\n"))?;
    fs::create_dir_all(served.join("updates"))?;
    let release = format!(r#"{{"tag_name":"v9.9.9","html_url":"{address}/pages/hello.html"}}"#);
    fs::write(served.join("updates/latest.json"), release)?;
    Ok((served, named))
}

fn copy(from: &Path, to: &Path) -> Result {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let path = entry.path();
        if path.is_file() {
            fs::copy(&path, to.join(entry.file_name()))?;
        }
    }
    Ok(())
}
