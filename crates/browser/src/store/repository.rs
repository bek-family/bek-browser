//! The repository the store reads: where it is and its key, as a file
//! names them (`url: …` and `key: …` in hexadecimal, a line each, as the
//! phone's `/etc/bek/repository` does); its index, fetched and opened only
//! when the key's signature over it holds.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use package::{Index, VerifyingKey};

use crate::apps::{cache_folder, write_whole};

/// bek-family's store: its apps, built from their repositories and signed
/// (github.com/bek-family/store).
const BEK_FAMILY: &str = "url: https://bek-family.github.io/store
key: b0531834dd3facc0df47934664f1698e8743b026cb72be14ae25c98f2639f44f";

/// The largest index read, and a signature's size.
const MOST_INDEX: u64 = 4 << 20;
const SIGNATURE: u64 = 64;

/// Where a repository is, and the key its index is signed with.
#[derive(Clone, Debug)]
pub struct Repository {
    url: String,
    key: VerifyingKey,
}

impl Repository {
    /// The repository `text` names; `None` when it names none.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let field = |name: &str| {
            text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')).map(str::trim)
        };
        let url = field("url")?.trim_end_matches('/').to_owned();
        let key: [u8; 32] = from_hex(field("key")?)?.try_into().ok()?;
        Some(Self { url, key: VerifyingKey::from_bytes(&key).ok()? })
    }

    /// The repository the browser is told of: the file `BEK_BROWSER_REPOSITORY`
    /// names, else `repository` in the browser's config folder, else
    /// bek-family's store; `None` when the file named names none.
    #[must_use]
    pub fn of_desktop() -> Option<Self> {
        let named = std::env::var_os("BEK_BROWSER_REPOSITORY").map(PathBuf::from);
        let file = named.unwrap_or_else(|| config_folder().join("repository"));
        match std::fs::read_to_string(&file) {
            Ok(text) => Self::parse(&text),
            Err(_) if std::env::var_os("BEK_BROWSER_REPOSITORY").is_none() => Self::bek_family(),
            Err(_) => None,
        }
    }

    /// bek-family's store.
    #[must_use]
    pub fn bek_family() -> Option<Self> {
        Self::parse(BEK_FAMILY)
    }

    /// The address of a file of the repository.
    #[must_use]
    pub fn at(&self, file: &str) -> String {
        format!("{}/{file}", self.url)
    }

    /// The repository's index, fetched, its signature holding, and kept;
    /// when it cannot be fetched, the one kept before.
    ///
    /// # Errors
    ///
    /// When it can neither be fetched nor was kept, or its signature does
    /// not hold.
    pub fn read(&self) -> Result<Read, String> {
        let kept = self.kept();
        let fetched = get(&self.newest("index.json"), MOST_INDEX)
            .and_then(|json| Ok((json, get(&self.newest("index.sig"), SIGNATURE)?)));
        match fetched {
            Ok((json, signature)) => {
                let index = Index::open(&json, &signature, &self.key)?;
                for (file, bytes) in [("index.json", json), ("index.sig", signature)] {
                    if let Err(error) = write_whole(&kept.join(file), &bytes) {
                        eprintln!("bek-browser: {}: {error}", kept.display());
                    }
                }
                Ok(Read { index, unreached: None })
            }
            Err(why) => {
                let read = |file| std::fs::read(kept.join(file)).map_err(|_| why.clone());
                let (json, signature) = (read("index.json")?, read("index.sig")?);
                let index = Index::open(&json, &signature, &self.key).map_err(|_| why.clone())?;
                Ok(Read { index, unreached: Some(why) })
            }
        }
    }

    /// The address of a file of the repository as it is this minute: a
    /// server's copies (GitHub Pages' are kept ten) are passed by.
    fn newest(&self, file: &str) -> String {
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        format!("{}?{}", self.at(file), since.as_secs() / 60)
    }

    /// Where its index is kept: a folder of its own, by its key.
    pub(super) fn kept(&self) -> PathBuf {
        let key = self.key.as_bytes().first_chunk().copied().unwrap_or_default();
        cache_folder().join("store").join(format!("{:016x}", u64::from_be_bytes(key)))
    }
}

/// An index read, and why the repository could not be reached, when it is
/// the one kept from before.
#[derive(Debug)]
pub struct Read {
    pub index: Index,
    pub unreached: Option<String>,
}

/// What asks the servers: one that does not answer in time is given up, so
/// that a network lost meanwhile holds nothing for ever.
#[must_use]
pub fn agent() -> ureq::Agent {
    const WAIT: Option<Duration> = Some(Duration::from_secs(12));
    let config = ureq::Agent::config_builder();
    let config = config.timeout_resolve(WAIT).timeout_connect(WAIT).timeout_send_request(WAIT);
    config.timeout_recv_response(WAIT).build().into()
}

/// What a server answers for `url`, no more than `most` bytes.
///
/// # Errors
///
/// When it does not answer, or answers more.
pub fn get(url: &str, most: u64) -> Result<Vec<u8>, String> {
    let mut answer = agent().get(url).call().map_err(|error| format!("{url}: {error}"))?;
    answer.body_mut().with_config().limit(most).read_to_vec().map_err(|error| error.to_string())
}

/// Where the browser's settings are: `$XDG_CONFIG_HOME/bek-browser`.
#[must_use]
pub fn config_folder() -> PathBuf {
    crate::apps::xdg("XDG_CONFIG_HOME", ".config").join("bek-browser")
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_repository_is_named_by_its_address_and_its_key() {
        let key = "3b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29";
        let named = format!("url: https://store.bek.uz/ \nkey: {key}\n");
        let repository = Repository::parse(&named).unwrap();
        assert_eq!(repository.at("index.json"), "https://store.bek.uz/index.json");
        assert!(Repository::parse("url: https://store.bek.uz\nkey: 12").is_none());
        assert!(Repository::parse("key: 00").is_none());
        let store = Repository::bek_family().expect("bek-family's store is named rightly");
        assert_eq!(store.at("index.json"), "https://bek-family.github.io/store/index.json");
    }

    #[test]
    fn the_config_folder_is_the_desktops() {
        assert!(config_folder().ends_with(Path::new("bek-browser")));
    }
}
