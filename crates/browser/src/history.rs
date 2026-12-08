//! The sites visited: each address, its title, how often and when last;
//! kept in `history.json` in the browser's data folder (in memory only,
//! for a private window). What is typed in the address field is matched
//! against it, and the start page shows the latest.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// How many sites are kept: the oldest go past it.
const MOST: usize = 5000;

/// A site visited.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub uri: String,
    pub title: String,
    pub visits: u32,
    /// When last, in seconds since 1970.
    pub last: i64,
}

impl Visit {
    /// What it is called: its title, else its address.
    #[must_use]
    pub fn label(&self) -> &str {
        if self.title.is_empty() { &self.uri } else { &self.title }
    }
}

/// The sites visited, and where they are kept.
#[derive(Debug, Default)]
pub struct History {
    file: Option<PathBuf>,
    list: Vec<Visit>,
}

impl History {
    /// The history kept in `folder`: empty when there is none yet.
    #[must_use]
    pub fn open(folder: &Path) -> Self {
        let file = folder.join("history.json");
        let list = fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self { file: Some(file), list: list.unwrap_or_default() }
    }

    /// A history kept nowhere: a private window's, gone with it.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// `uri` visited at `now`. Only the web is kept: not files, not the
    /// browser's own pages.
    pub fn visited(&mut self, uri: &str, now: i64) {
        if !(uri.starts_with("https://") || uri.starts_with("http://")) {
            return;
        }
        match self.list.iter_mut().find(|visit| visit.uri == uri) {
            Some(visit) => {
                visit.visits += 1;
                visit.last = now;
            }
            None => {
                self.list.push(Visit {
                    uri: uri.to_owned(),
                    title: String::new(),
                    visits: 1,
                    last: now,
                });
            }
        }
        if self.list.len() > MOST {
            self.list.sort_by_key(|visit| std::cmp::Reverse(visit.last));
            self.list.truncate(MOST);
        }
        self.save();
    }

    /// `uri`'s title, as its page says it.
    pub fn titled(&mut self, uri: &str, title: &str) {
        if let Some(visit) =
            self.list.iter_mut().find(|visit| visit.uri == uri && visit.title != title)
        {
            title.clone_into(&mut visit.title);
            self.save();
        }
    }

    /// The `count` sites visited last, the latest first.
    #[must_use]
    pub fn recent(&self, count: usize) -> Vec<&Visit> {
        let mut recent: Vec<&Visit> = self.list.iter().collect();
        recent.sort_by_key(|visit| std::cmp::Reverse(visit.last));
        recent.truncate(count);
        recent
    }

    /// The sites `text` reads as, at most `count`: those whose address
    /// (past its scheme and `www.`) starts with it first, then those whose
    /// address or title holds it; the most visited first in each.
    #[must_use]
    pub fn matching(&self, text: &str, count: usize) -> Vec<&Visit> {
        let text = text.trim().to_lowercase();
        if text.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(bool, &Visit)> = self
            .list
            .iter()
            .filter_map(|visit| {
                let bare = bare(&visit.uri).to_lowercase();
                let starts = bare.starts_with(&text);
                let holds =
                    starts || bare.contains(&text) || visit.title.to_lowercase().contains(&text);
                holds.then_some((starts, visit))
            })
            .collect();
        found.sort_by_key(|(starts, visit)| {
            (
                std::cmp::Reverse(*starts),
                std::cmp::Reverse(visit.visits),
                std::cmp::Reverse(visit.last),
            )
        });
        found.into_iter().take(count).map(|(_, visit)| visit).collect()
    }

    /// Every site forgotten.
    pub fn clear(&mut self) {
        self.list.clear();
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let written =
            serde_json::to_vec(&self.list).map_err(std::io::Error::other).and_then(|json| {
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

/// An address past its scheme and a leading `www.`: what a person types.
#[must_use]
pub fn bare(uri: &str) -> &str {
    let rest = uri.split_once("://").map_or(uri, |(_, rest)| rest);
    rest.strip_prefix("www.").unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_typed_the_way_it_starts_comes_before_one_that_only_holds_it() {
        let mut history = History::in_memory();
        history.visited("https://news.bek.uz/", 1);
        history.visited("https://www.bek.uz/", 2);
        history.visited("https://bek.uz/apps", 3);
        history.visited("https://bek.uz/apps", 4);
        history.titled("https://news.bek.uz/", "Bek news");
        let found: Vec<&str> = history.matching("bek", 5).iter().map(|v| v.uri.as_str()).collect();
        assert_eq!(found, ["https://bek.uz/apps", "https://www.bek.uz/", "https://news.bek.uz/"]);
        assert_eq!(history.matching("NEWS", 5)[0].label(), "Bek news");
        assert_eq!(history.matching("  ", 5), Vec::<&Visit>::new());
    }

    #[test]
    fn only_the_web_is_kept_the_latest_first_and_it_is_read_back() {
        let folder = std::env::temp_dir().join(format!("bek-history-{}", std::process::id()));
        let mut history = History::open(&folder);
        history.visited("file:///tmp/a.html", 1);
        history.visited("bek://start", 2);
        history.visited("https://a.uz/", 3);
        history.visited("https://b.uz/", 4);
        let read = History::open(&folder);
        let recent: Vec<&str> = read.recent(5).iter().map(|v| v.uri.as_str()).collect();
        assert_eq!(recent, ["https://b.uz/", "https://a.uz/"]);
        history.clear();
        assert_eq!(History::open(&folder).recent(5), Vec::<&Visit>::new());
        let _ = fs::remove_dir_all(folder);
    }
}
