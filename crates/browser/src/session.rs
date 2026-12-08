//! The tabs the windows had open, kept in `session.json` in the browser's
//! data folder as they change, so that the next start opens them again. A
//! private window keeps none; a window closed while others stay open is
//! forgotten, the last one closed kept.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A window's tabs: their addresses in order, and which was in front.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<String>,
    pub front: usize,
}

/// The windows' sessions, as the file keeps them.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    windows: Vec<Session>,
}

/// Where the sessions are kept.
#[must_use]
pub fn file() -> PathBuf {
    crate::apps::data_folder().join("session.json")
}

impl Session {
    /// The windows' sessions kept in `file`, the first window's first;
    /// none when there are none, or they cannot be read.
    #[must_use]
    pub fn read_all(file: &Path) -> Vec<Self> {
        let kept: Option<Kept> =
            fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok());
        let mut windows = kept.unwrap_or_default().windows;
        windows.retain(|session| !session.tabs.is_empty());
        windows
    }

    /// The windows' `sessions` kept in `file`, for the next start.
    pub fn keep_all(sessions: &[Session], file: &Path) {
        let kept = Kept { windows: sessions.to_vec() };
        let written = serde_json::to_vec(&kept).map_err(std::io::Error::other).and_then(|json| {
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
    fn sessions_are_read_back_as_they_were_kept_and_an_empty_one_is_none() {
        let file = std::env::temp_dir().join(format!("bek-session-{}.json", std::process::id()));
        let one = Session { tabs: vec!["https://a.uz/".into(), "bek://start".into()], front: 1 };
        let other = Session { tabs: vec!["https://b.uz/".into()], front: 0 };
        Session::keep_all(&[one.clone(), Session::default(), other.clone()], &file);
        assert_eq!(Session::read_all(&file), [one, other]);
        fs::write(&file, "{").unwrap();
        assert_eq!(Session::read_all(&file), []);
        let _ = fs::remove_file(file);
    }
}
