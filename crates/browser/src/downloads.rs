//! Files the pages download: each one's name, where it goes, and how far
//! along it is; the newest first. Where a file goes is decided here, so
//! that a download never writes over a file that is there.

use std::path::{Path, PathBuf};

/// How far a download has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Under way, this many percent along.
    Going(u8),
    Done,
    Failed,
}

/// A download, by the number the platform's window knows it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub id: u64,
    pub name: String,
    pub path: PathBuf,
    pub state: State,
}

/// What the platform's window says of a download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// It began, into `path`.
    Started(PathBuf),
    Progress(u8),
    Done,
    Failed,
}

/// The downloads of a window, the newest first.
#[derive(Debug, Default)]
pub struct Downloads {
    list: Vec<Download>,
}

impl Downloads {
    /// What the platform's window said of download `id`.
    pub fn told(&mut self, id: u64, news: News) {
        if let News::Started(path) = news {
            let name =
                path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            self.list.insert(0, Download { id, name, path, state: State::Going(0) });
            return;
        }
        let Some(download) = self.list.iter_mut().find(|download| download.id == id) else {
            return;
        };
        download.state = match news {
            News::Progress(percent) => State::Going(percent.min(100)),
            News::Done => State::Done,
            News::Failed | News::Started(_) => State::Failed,
        };
    }

    #[must_use]
    pub fn all(&self) -> &[Download] {
        &self.list
    }

    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Download> {
        self.list.iter().find(|download| download.id == id)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// The name a file is saved under when the site suggests none.
const UNNAMED: &str = "download";

/// Where a file the site calls `suggested` goes in `folder`: under that
/// name (only its last part, so that no name reaches outside the folder),
/// or with ` (2)`, ` (3)`… before its extension while the name is taken.
pub fn destination(folder: &Path, suggested: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let name = suggested.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let name = if name.is_empty() || name == "." || name == ".." { UNNAMED } else { name };
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (name, None),
    };
    let mut path = folder.join(name);
    let mut number = 2;
    while exists(&path) {
        let numbered = match extension {
            Some(extension) => format!("{stem} ({number}).{extension}"),
            None => format!("{stem} ({number})"),
        };
        path = folder.join(numbered);
        number += 1;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_name_gets_a_number_before_its_extension() {
        let folder = Path::new("/home/u/Downloads");
        let taken = |path: &Path| {
            ["report.pdf", "report (2).pdf", "notes"].iter().any(|name| path == folder.join(name))
        };
        assert_eq!(destination(folder, "photo.png", taken), folder.join("photo.png"));
        assert_eq!(destination(folder, "report.pdf", taken), folder.join("report (3).pdf"));
        assert_eq!(destination(folder, "notes", taken), folder.join("notes (2)"));
    }

    #[test]
    fn a_name_cannot_reach_outside_the_folder() {
        let folder = Path::new("/home/u/Downloads");
        let none = |_: &Path| false;
        assert_eq!(destination(folder, "../../.bashrc", none), folder.join(".bashrc"));
        assert_eq!(destination(folder, "..", none), folder.join("download"));
        assert_eq!(destination(folder, "  ", none), folder.join("download"));
    }

    #[test]
    fn a_download_goes_from_started_to_done_the_newest_first() {
        let mut downloads = Downloads::default();
        downloads.told(1, News::Started("/d/a.zip".into()));
        downloads.told(2, News::Started("/d/b.zip".into()));
        downloads.told(1, News::Progress(40));
        downloads.told(2, News::Failed);
        let states: Vec<_> = downloads.all().iter().map(|d| (d.name.as_str(), d.state)).collect();
        assert_eq!(states, [("b.zip", State::Failed), ("a.zip", State::Going(40))]);
        downloads.told(1, News::Done);
        assert_eq!(downloads.get(1).map(|d| d.state), Some(State::Done));
    }
}
