//! The programs the repository packs — the browser, and the store apart
//! from it (`--store`) — and what each package says of its program.

use std::fs;

use crate::{Result, root};

/// A program packed.
#[derive(Debug, PartialEq, Eq)]
pub struct Product {
    /// Its package's name, its crate's and its file's.
    pub name: &'static str,
    /// Its name on the desktop: its entry's, icon's and metainfo's, and
    /// its Flatpak manifest's.
    pub id: &'static str,
    /// What its window is titled as it opens.
    pub title: &'static str,
    /// The manifest its version is in.
    manifest: &'static str,
    pub homepage: &'static str,
    /// Debian's section it is in, and what its package is said to be: a
    /// line, and some more of them.
    pub section: &'static str,
    pub summary: &'static str,
    pub about: [&'static str; 3],
}

pub const BROWSER: Product = Product {
    name: "bek-browser",
    id: "io.github.bek_family.Browser",
    title: "bek-browser",
    manifest: "Cargo.toml",
    homepage: "https://github.com/bek-family/bek-browser",
    section: "web",
    summary: "browser for the web and for Bek apps",
    about: [
        "The web through WebKitGTK, and Bek apps — WebAssembly components",
        "drawn by the browser's own engine, each permission declared and",
        "granted — from a signed store.",
    ],
};

pub const STORE: Product = Product {
    name: "bek-store",
    id: "io.github.bek_family.Store",
    title: "Bek Store",
    manifest: "crates/bek-store/Cargo.toml",
    homepage: "https://github.com/bek-family/store",
    section: "admin",
    summary: "store of Bek apps",
    about: [
        "Bek apps — WebAssembly components drawn by Bek's own engine, each",
        "permission declared and granted — found, installed, updated and",
        "opened in windows of their own.",
    ],
};

impl Product {
    /// The program `arguments` name: the store for `--store`, else the
    /// browser.
    pub fn named(arguments: &[String]) -> Result<&'static Self> {
        match arguments {
            [] => Ok(&BROWSER),
            [only] if only == "--store" => Ok(&STORE),
            _ => Err("only --store may follow".into()),
        }
    }

    /// Its version, as its manifest says it.
    pub fn version(&self) -> Result<String> {
        let manifest = fs::read_to_string(root().join(self.manifest))?;
        let line = manifest.lines().find(|line| line.starts_with("version = "));
        let version = line.ok_or("no version")?.trim_start_matches("version = ");
        Ok(version.trim_matches('"').to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_is_packed_when_it_is_named_and_has_a_version_of_its_own() {
        assert_eq!(Product::named(&[]).unwrap(), &BROWSER);
        assert_eq!(Product::named(&["--store".to_owned()]).unwrap(), &STORE);
        assert!(Product::named(&["--shop".to_owned()]).is_err());
        assert_eq!(STORE.version().unwrap().split('.').count(), 3);
    }
}
