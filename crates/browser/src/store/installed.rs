//! The apps installed from the store: each one's package, kept in the
//! browser's data folder (`packages/<name>.wasm`), and what is known of it
//! in `installed.json` — its version, its publisher, its words, what its
//! manifest says it may do and what of that the person lets it.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// An app installed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub title: String,
    pub about: String,
    /// What its manifest says it may do more than draw: `storage`,
    /// `network`, `files`, `notify`…
    pub needs: Vec<String>,
    /// Of those, what the person lets it do: all of them, until they take
    /// one back.
    pub allowed: Vec<String>,
}

/// The apps installed, as the browser keeps them; by default none, kept
/// nowhere (a store of no repository installs none).
#[derive(Debug, Default)]
pub struct Shelf {
    folder: PathBuf,
    list: Vec<Installed>,
}

impl Shelf {
    /// The apps installed in `folder`: none when it has none, or its list
    /// cannot be read.
    #[must_use]
    pub fn open(folder: PathBuf) -> Self {
        let text = fs::read(folder.join("installed.json")).unwrap_or_default();
        let list = serde_json::from_slice(&text).unwrap_or_default();
        Self { folder, list }
    }

    #[must_use]
    pub fn all(&self) -> &[Installed] {
        &self.list
    }

    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Installed> {
        self.list.iter().find(|app| app.name == name)
    }

    /// Where `name`'s package is kept.
    #[must_use]
    pub fn package(&self, name: &str) -> PathBuf {
        self.folder.join("packages").join(format!("{name}.wasm"))
    }

    /// The URI `name`'s package is opened from, when it is installed.
    #[must_use]
    pub fn source(&self, name: &str) -> Option<String> {
        self.find(name)?;
        Some(format!("file://{}", self.package(name).display()))
    }

    /// `app` kept, in the place of the one of its name.
    ///
    /// # Errors
    ///
    /// When the list cannot be written.
    pub fn put(&mut self, app: Installed) -> io::Result<()> {
        match self.list.iter_mut().find(|kept| kept.name == app.name) {
            Some(kept) => *kept = app,
            None => self.list.push(app),
        }
        self.save()
    }

    /// `name` taken away: its package, what it kept, and its line.
    ///
    /// # Errors
    ///
    /// When the list cannot be written.
    pub fn remove(&mut self, name: &str) -> io::Result<()> {
        let _ = fs::remove_file(self.package(name));
        let _ = fs::remove_dir_all(self.folder.join("apps").join(name));
        self.list.retain(|app| app.name != name);
        self.save()
    }

    /// `name` let do `need` (`on`), or no longer.
    ///
    /// # Errors
    ///
    /// When the list cannot be written.
    pub fn allow(&mut self, name: &str, need: &str, on: bool) -> io::Result<()> {
        let Some(app) = self.list.iter_mut().find(|app| app.name == name) else {
            return Ok(());
        };
        app.allowed.retain(|allowed| allowed != need);
        if on && app.needs.iter().any(|declared| declared == need) {
            app.allowed.push(need.to_owned());
        }
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let json = serde_json::to_vec_pretty(&self.list).map_err(io::Error::other)?;
        let (part, path) = (self.folder.join("installed.part"), self.folder.join("installed.json"));
        fs::write(&part, json)?;
        fs::rename(part, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn todo() -> Installed {
        let needs = vec!["storage".to_owned(), "notify".to_owned()];
        Installed {
            name: "todo".into(),
            version: "1".into(),
            publisher: "bek".into(),
            title: "Todo".into(),
            about: "Tasks".into(),
            allowed: needs.clone(),
            needs,
        }
    }

    #[test]
    fn what_is_installed_is_kept_and_read_back_and_a_need_taken_back() {
        let folder = std::env::temp_dir().join(format!("bek-shelf-{}", std::process::id()));
        let mut shelf = Shelf::open(folder.clone());
        shelf.put(todo()).unwrap();
        shelf.allow("todo", "notify", false).unwrap();
        shelf.allow("todo", "camera", true).unwrap();
        let read = Shelf::open(folder.clone());
        assert_eq!(
            read.find("todo").map(|app| app.allowed.clone()),
            Some(vec!["storage".to_owned()])
        );
        shelf.remove("todo").unwrap();
        assert_eq!(Shelf::open(folder.clone()).all(), []);
        let _ = fs::remove_dir_all(folder);
    }
}
