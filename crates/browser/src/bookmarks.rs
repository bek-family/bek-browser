//! The sites a person keeps: each address and its title, in the order
//! kept, in `bookmarks.json` in the browser's data folder. The star in the
//! address field keeps the page in front or lets it go; the start page and
//! the address field's suggestions show them.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A site kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub uri: String,
    pub title: String,
}

impl Bookmark {
    /// What it is called: its title, else its address.
    #[must_use]
    pub fn label(&self) -> &str {
        if self.title.is_empty() { &self.uri } else { &self.title }
    }
}

/// The sites kept, and where.
#[derive(Debug, Default)]
pub struct Bookmarks {
    file: Option<PathBuf>,
    list: Vec<Bookmark>,
}

impl Bookmarks {
    /// The bookmarks kept in `folder`: none when there are none yet.
    #[must_use]
    pub fn open(folder: &Path) -> Self {
        let file = folder.join("bookmarks.json");
        let list = fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self { file: Some(file), list: list.unwrap_or_default() }
    }

    #[must_use]
    pub fn all(&self) -> &[Bookmark] {
        &self.list
    }

    #[must_use]
    pub fn has(&self, uri: &str) -> bool {
        self.list.iter().any(|kept| kept.uri == uri)
    }

    /// `uri` kept, under `title`, or let go when it was kept: whether it
    /// is kept now.
    pub fn toggle(&mut self, uri: &str, title: &str) -> bool {
        let kept = !self.has(uri);
        if kept {
            self.list.push(Bookmark { uri: uri.to_owned(), title: title.to_owned() });
        } else {
            self.list.retain(|bookmark| bookmark.uri != uri);
        }
        self.save();
        kept
    }

    /// The bookmarks whose address or title holds `text`, at most `count`.
    #[must_use]
    pub fn matching(&self, text: &str, count: usize) -> Vec<&Bookmark> {
        let text = text.trim().to_lowercase();
        if text.is_empty() {
            return Vec::new();
        }
        let holds = |bookmark: &&Bookmark| {
            bookmark.uri.to_lowercase().contains(&text)
                || bookmark.title.to_lowercase().contains(&text)
        };
        self.list.iter().filter(holds).take(count).collect()
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let written =
            serde_json::to_vec_pretty(&self.list).map_err(std::io::Error::other).and_then(|json| {
                if let Some(folder) = file.parent() {
                    fs::create_dir_all(folder)?;
                }
                let part = file.with_extension("part");
                fs::write(&part, json)?;
                fs::rename(part, file)
            });
        if let Err(error) = written {
            eprintln!("bek-browser: {}: {error}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_kept_is_found_read_back_and_let_go() {
        let folder = std::env::temp_dir().join(format!("bek-bookmarks-{}", std::process::id()));
        let mut bookmarks = Bookmarks::open(&folder);
        assert!(bookmarks.toggle("https://bek.uz/", "Bek"));
        assert!(Bookmarks::open(&folder).has("https://bek.uz/"));
        assert_eq!(bookmarks.matching("bek", 3)[0].label(), "Bek");
        assert!(!bookmarks.toggle("https://bek.uz/", "Bek"));
        assert_eq!(Bookmarks::open(&folder).all(), []);
        let _ = fs::remove_dir_all(folder);
    }
}
