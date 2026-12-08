//! Where what is typed in the address field leads: a page on the web, a
//! file of this computer, or a search, each as the URI a page loads. A
//! file that exists beats a guess at a site, and a guess at a site beats a
//! search, so a guess never hides something that is there.

use std::fmt::Write as _;
use std::path::Path;

/// How far a page can be trusted to be what its address says, as the
/// field's sign shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    /// Over HTTPS.
    Secure,
    /// Over plain HTTP: anyone on the way can read and change it.
    Insecure,
    /// Over HTTPS, but with a certificate that is not trusted.
    Untrusted,
    /// A file of this computer.
    Local,
    /// The browser's own: a blank page, or nothing yet.
    Internal,
}

/// The schemes an address is taken to carry already.
const SCHEMES: [&str; 5] = ["http://", "https://", "file://", "about:", "bek://"];
/// Hosts reached over plain HTTP when typed bare: a developer's own
/// machine, which seldom has a certificate.
const LOCAL_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
/// Where a search goes; the words follow, encoded.
pub const SEARCH: &str = "https://duckduckgo.com/?q=";

/// The blank page, which the field shows as empty.
pub const BLANK: &str = "about:blank";
/// The start page a new tab opens on: the apps installed, and the store.
pub const START: &str = "bek://start";
/// The browser's settings.
pub const SETTINGS: &str = "bek://settings";
/// What an app installed from the store is opened by: `bek://<name>`.
pub const APP: &str = "bek://";

/// The URI `text` leads to, `exists` saying which files there are; `None`
/// for nothing but spaces.
#[must_use]
pub fn resolve(text: &str, exists: impl Fn(&Path) -> bool) -> Option<String> {
    resolve_searching(text, exists, SEARCH)
}

/// As [`resolve`], words searched for at `search` (the words follow it).
#[must_use]
pub fn resolve_searching(
    text: &str,
    exists: impl Fn(&Path) -> bool,
    search: &str,
) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if SCHEMES.iter().any(|scheme| text.starts_with(scheme)) {
        return Some(text.to_owned());
    }
    if exists(Path::new(text)) {
        return Some(file_uri(Path::new(text)));
    }
    if looks_like_a_host(text) {
        let host = text.split(['/', '?', '#']).next().unwrap_or(text);
        let name = host.rsplit_once(':').filter(|(_, port)| is_port(port)).map_or(host, |(n, _)| n);
        let scheme = if LOCAL_HOSTS.contains(&name) { "http" } else { "https" };
        return Some(format!("{scheme}://{text}"));
    }
    Some(format!("{search}{}", encoded(text)))
}

/// What the field shows for the page at `uri`: nothing for the blank page.
#[must_use]
pub fn shown(uri: &str) -> &str {
    if uri == BLANK || uri == START { "" } else { uri }
}

/// The `file://` URI of `path`, made absolute from where the browser
/// started; its bytes other than a path's own characters encoded.
fn file_uri(path: &Path) -> String {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut uri = String::from("file://");
    for byte in absolute.to_string_lossy().bytes() {
        match byte {
            b'/' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                uri.push(char::from(byte));
            }
            _ => {
                let _ = write!(uri, "%{byte:02X}");
            }
        }
    }
    uri
}

/// How far the page at `uri` can be trusted.
#[must_use]
pub fn security(uri: &str) -> Security {
    if uri.starts_with("https://") {
        Security::Secure
    } else if uri.starts_with("http://") {
        Security::Insecure
    } else if uri.starts_with("file://") {
        Security::Local
    } else {
        Security::Internal
    }
}

/// Whether `text` reads as a host, with or without a path: no spaces, and
/// a dot in its name, a port, or a local host's name.
fn looks_like_a_host(text: &str) -> bool {
    if text.contains(char::is_whitespace) {
        return false;
    }
    let host = text.split(['/', '?', '#']).next().unwrap_or(text);
    let (name, port) =
        host.rsplit_once(':').map_or((host, None), |(name, port)| (name, Some(port)));
    if port.is_some_and(|port| !is_port(port)) {
        return false;
    }
    let dotted = name.split('.').count() > 1 && name.split('.').all(|label| !label.is_empty());
    dotted || port.is_some() || LOCAL_HOSTS.contains(&name)
}

fn is_port(text: &str) -> bool {
    !text.is_empty() && text.len() <= 5 && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `text` with its `%XX` escapes turned back into their bytes: a file
/// URI's path as the file system names it. An escape that is not one is
/// kept as it is.
#[must_use]
pub fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(byte) = escaped {
            out.push(byte);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether the page at `uri` is a Bek app: a WebAssembly component, by its
/// path's extension.
#[must_use]
pub fn is_app(uri: &str) -> bool {
    let path = uri.split(['?', '#']).next().unwrap_or(uri);
    path.to_ascii_lowercase().ends_with(".wasm") || installed_app(uri).is_some()
}

/// The app installed that `uri` opens (`bek://todo`), if it opens one.
#[must_use]
pub fn installed_app(uri: &str) -> Option<&str> {
    let name = uri.strip_prefix(APP)?.trim_end_matches('/');
    let lawful = !name.is_empty()
        && uri != START
        && uri != SETTINGS
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    lawful.then_some(name)
}

/// `text` as a query's value: letters, digits and `-._~` as they are, a
/// space as `+`, every other byte as `%XX`.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(byte));
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &Path) -> bool {
        false
    }

    fn uri(text: &str) -> String {
        resolve(text, none).unwrap()
    }

    #[test]
    fn an_address_with_a_scheme_is_kept_as_it_is() {
        assert_eq!(uri(" https://example.com/a "), "https://example.com/a");
        assert_eq!(uri("about:blank"), "about:blank");
    }

    #[test]
    fn a_file_that_exists_beats_a_guess_at_a_site() {
        let exists = |path: &Path| path == Path::new("/tmp/my page.html");
        assert_eq!(resolve("/tmp/my page.html", exists).unwrap(), "file:///tmp/my%20page.html");
        assert_eq!(uri("example.com"), "https://example.com");
    }

    #[test]
    fn a_file_uri_decodes_back_to_its_path_and_an_app_is_its_component() {
        assert_eq!(decoded("/tmp/my%20page.html"), "/tmp/my page.html");
        assert_eq!(decoded("/a/o%CA%BBzbek%zz"), "/a/oʻzbek%zz");
        assert!(is_app("https://bek.uz/apps/todo.wasm?v=2"));
        assert!(is_app("file:///home/u/Notes.WASM"));
        assert!(!is_app("https://bek.uz/wasm/"));
    }

    #[test]
    fn the_blank_page_shows_as_an_empty_field() {
        assert_eq!(shown(BLANK), "");
        assert_eq!(shown("https://bek.uz/"), "https://bek.uz/");
    }

    #[test]
    fn a_host_is_reached_over_https_and_a_local_one_over_http() {
        assert_eq!(uri("bek.uz/apps?x=1"), "https://bek.uz/apps?x=1");
        assert_eq!(uri("localhost:8000/a"), "http://localhost:8000/a");
        assert_eq!(uri("127.0.0.1"), "http://127.0.0.1");
        assert_eq!(uri("router:8080"), "https://router:8080");
    }

    #[test]
    fn words_are_a_search() {
        assert_eq!(uri("rust"), format!("{SEARCH}rust"));
        assert_eq!(uri("oʻzbek tili?"), format!("{SEARCH}o%CA%BBzbek+tili%3F"));
        assert_eq!(uri("a..b"), format!("{SEARCH}a..b"), "an empty label is not a host");
        assert_eq!(uri("time: now"), format!("{SEARCH}time%3A+now"));
        assert_eq!(resolve("   ", none), None);
    }

    #[test]
    fn the_sign_follows_the_scheme() {
        assert_eq!(security("https://bek.uz"), Security::Secure);
        assert_eq!(security("http://bek.uz"), Security::Insecure);
        assert_eq!(security("file:///tmp/a.html"), Security::Local);
        assert_eq!(security("about:blank"), Security::Internal);
    }
}
