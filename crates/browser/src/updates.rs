//! Whether a newer bek-browser is out: the latest release of its GitHub
//! repository (or what `BEK_BROWSER_UPDATES` names), asked on a thread at
//! most once a day, or when the settings page asks. A Flatpak is kept up
//! to date by Flatpak: it is not asked.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::apps::{Waker, cache_folder};
use crate::store::repository;

/// Where the latest release is told.
const LATEST: &str = "https://api.github.com/repos/bek-family/bek-browser/releases/latest";
/// How long a check is good for, before the browser asks again by itself.
const DAILY: Duration = Duration::from_hours(24);
/// The most an answer may be.
const MOST: u64 = 1 << 20;

/// A release, as its page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// Its page, where it is downloaded.
    pub page: String,
}

/// What is known of updates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    NotChecked,
    Checking,
    UpToDate,
    Available(Release),
    Failed(String),
    /// Flatpak updates it.
    ByFlatpak,
}

/// The checks, and what they found.
pub struct Updates {
    state: State,
    coming: Option<Receiver<Result<Option<Release>, String>>>,
    source: Option<String>,
    /// Where the time of the last check is kept; none for a test's.
    stamp: Option<PathBuf>,
    waker: Waker,
}

/// A release as GitHub's API tells it.
#[derive(Deserialize)]
struct Told {
    tag_name: String,
    html_url: String,
}

impl Updates {
    /// The desktop's: of GitHub's latest release, or none for a Flatpak.
    #[must_use]
    pub fn of_desktop() -> Self {
        let flatpak = std::env::var_os("FLATPAK_ID").is_some();
        let source = std::env::var("BEK_BROWSER_UPDATES").unwrap_or_else(|_| LATEST.to_owned());
        Self {
            state: if flatpak { State::ByFlatpak } else { State::NotChecked },
            coming: None,
            source: (!flatpak).then_some(source),
            stamp: Some(cache_folder().join("updates-checked")),
            waker: Arc::new(|| {}),
        }
    }

    /// Updates asked of `source`, the time of a check kept nowhere: a
    /// test's; none when `source` is none.
    #[must_use]
    pub fn of(source: Option<&str>) -> Self {
        Self {
            state: State::NotChecked,
            coming: None,
            source: source.map(str::to_owned),
            stamp: None,
            waker: Arc::new(|| {}),
        }
    }

    /// Updates already known to be `state`: what a test of their showing
    /// has.
    #[cfg(test)]
    pub(crate) fn known(state: State) -> Self {
        Self { state, ..Self::of(None) }
    }

    #[must_use]
    pub fn state(&self) -> &State {
        &self.state
    }

    /// What wakes the window when a check is answered; a check made then
    /// when the last was a day ago or more.
    pub fn set_waker(&mut self, waker: Waker) {
        self.waker = waker;
        let last = self.stamp.as_ref().and_then(|stamp| fs::metadata(stamp).ok()?.modified().ok());
        let due = last
            .is_none_or(|last| SystemTime::now().duration_since(last).unwrap_or_default() >= DAILY);
        if due && self.state == State::NotChecked {
            self.check();
        }
    }

    /// The latest release asked for, on a thread.
    pub fn check(&mut self) {
        let Some(source) = self.source.clone() else {
            return;
        };
        if self.state == State::Checking {
            return;
        }
        if let Some(stamp) = &self.stamp {
            let kept = stamp
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(stamp, ""));
            if let Err(error) = kept {
                eprintln!("bek-browser: {}: {error}", stamp.display());
            }
        }
        let (sender, receiver) = mpsc::channel();
        let waker = Arc::clone(&self.waker);
        let started = std::thread::Builder::new().name("updates".to_owned()).spawn(move || {
            let _ = sender.send(latest(&source));
            waker();
        });
        if started.is_ok() {
            (self.state, self.coming) = (State::Checking, Some(receiver));
        }
    }

    /// The answer taken in, if it has come: whether anything changed.
    pub fn poll(&mut self) -> bool {
        let Some(coming) = &self.coming else {
            return false;
        };
        let answer = match coming.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("the check stopped".to_owned()),
            Ok(answer) => answer,
        };
        self.coming = None;
        self.state = match answer {
            Ok(Some(release)) if newer(&release.version, env!("CARGO_PKG_VERSION")) => {
                State::Available(release)
            }
            Ok(_) => State::UpToDate,
            Err(why) => State::Failed(why),
        };
        true
    }
}

/// The latest release `source` tells of; none when there is none yet.
fn latest(source: &str) -> Result<Option<Release>, String> {
    let json = match repository::get(source, MOST) {
        Ok(json) => json,
        // GitHub's answer for a repository of no release.
        Err(error) if error.contains("404") => return Ok(None),
        Err(error) => return Err(error),
    };
    let told: Told = serde_json::from_slice(&json).map_err(|error| error.to_string())?;
    let version = told.tag_name.trim_start_matches('v').to_owned();
    Ok(Some(Release { version, page: told.html_url }))
}

/// Whether `version` is newer than `current`, each `1.2.3`.
fn newer(version: &str, current: &str) -> bool {
    let parts = |version: &str| -> Vec<u64> {
        let release = version.split(['-', '+']).next().unwrap_or_default();
        release.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    parts(version) > parts(current)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::time::Instant;

    use super::*;

    /// A server that answers every request with `status` and `body`.
    fn served(status: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let _ = BufReader::new(&stream).read_line(&mut line);
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream
                    .write_all(head.as_bytes())
                    .and_then(|()| stream.write_all(body.as_bytes()));
            }
        });
        format!("http://127.0.0.1:{port}/latest")
    }

    fn checked(source: &str) -> State {
        let mut updates = Updates::of(Some(source));
        updates.check();
        let started = Instant::now();
        while !updates.poll() {
            assert!(started.elapsed() < Duration::from_secs(10), "no answer");
            std::thread::sleep(Duration::from_millis(10));
        }
        updates.state().clone()
    }

    #[test]
    fn a_newer_release_is_offered_with_its_page_and_an_older_one_is_not() {
        let json = r#"{"tag_name":"v99.0.0","html_url":"https://example.com/r","name":"x"}"#;
        let release = Release { version: "99.0.0".into(), page: "https://example.com/r".into() };
        assert_eq!(checked(&served("200 OK", json)), State::Available(release));
        let old = r#"{"tag_name":"v0.0.1","html_url":"https://example.com/r"}"#;
        assert_eq!(checked(&served("200 OK", old)), State::UpToDate);
    }

    #[test]
    fn no_release_yet_is_up_to_date_and_a_wrong_answer_says_why() {
        assert_eq!(checked(&served("404 Not Found", "")), State::UpToDate);
        assert!(matches!(checked(&served("200 OK", "<html>")), State::Failed(_)));
        assert_eq!(Updates::of(None).state(), &State::NotChecked);
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.99.0"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0-beta.1", "0.1.0"));
    }
}
