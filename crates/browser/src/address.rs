//! Where an address leads: a page on the web, or a file of this computer.
//! A file that exists beats a guess at a site, so a guess never hides
//! something that is there.

use std::path::{Path, PathBuf};

/// What an address names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A URI the web view loads as it is.
    Uri(String),
    /// A file, which the window names by its URI.
    File(PathBuf),
}

/// The schemes an address is taken to carry already.
const SCHEMES: [&str; 4] = ["http://", "https://", "file://", "about:"];

/// Where `text` leads, `exists` saying which files there are.
#[must_use]
pub fn resolve(text: &str, exists: impl Fn(&Path) -> bool) -> Target {
    let text = text.trim();
    if SCHEMES.iter().any(|scheme| text.starts_with(scheme)) {
        return Target::Uri(text.to_owned());
    }
    if exists(Path::new(text)) {
        return Target::File(PathBuf::from(text));
    }
    Target::Uri(format!("https://{text}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &Path) -> bool {
        false
    }

    #[test]
    fn an_address_with_a_scheme_is_kept_as_it_is() {
        assert_eq!(
            resolve(" https://example.com/a ", none),
            Target::Uri("https://example.com/a".into())
        );
        assert_eq!(resolve("about:blank", none), Target::Uri("about:blank".into()));
    }

    #[test]
    fn a_file_that_exists_beats_a_guess_at_a_site() {
        let exists = |path: &Path| path == Path::new("page.html");
        assert_eq!(resolve("page.html", exists), Target::File("page.html".into()));
        assert_eq!(resolve("example.com", exists), Target::Uri("https://example.com".into()));
    }
}
