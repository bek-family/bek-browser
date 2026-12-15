//! What a desktop tells an app that a phone would: its language, its time
//! zone, its theme, where the app keeps its store and finds shared files.
//! A desktop has no phone's calls, messages or camera: those an app asks
//! for find nothing.

use std::path::PathBuf;

use apphost::{AlarmState, Cameras, Context, Manifest, Network, Setup, System};

use super::Waker;

/// The language an app is told when the desktop says none.
const DEFAULT_LOCALE: &str = "en-US";
/// The need to reach the sites a manifest names, among its other needs.
pub const NETWORK: &str = "network";
/// The languages Bek apps are written in; another falls back to English.
const LANGUAGES: [&str; 3] = ["en", "uz", "ru"];

/// What an app starts with: what its manifest says it may do, less what
/// the person took back (`allowed`, for an app installed from the store).
pub fn setup(
    manifest: Option<&Manifest>,
    allowed: Option<&[String]>,
    (locale, dark): (&str, bool),
    waker: Waker,
) -> Setup {
    let name = manifest.map_or("unnamed", |manifest| manifest.name.as_str());
    let language = locale.split('-').next().unwrap_or("en");
    let may = |need: &str| allowed.is_none_or(|allowed| allowed.iter().any(|kept| kept == need));
    let mut needs = manifest.map(|manifest| manifest.needs.clone()).unwrap_or_default();
    needs.retain(|need| may(need));
    let shared = needs.iter().any(|need| need == "files").then(shared_folder);
    let origins = manifest.filter(|_| may(NETWORK)).map(|m| m.network.clone()).unwrap_or_default();
    Setup {
        data: data_folder().join("apps").join(name),
        context: context(locale, dark, language),
        needs,
        alarm: AlarmState::default(),
        woken: false,
        network: Network::new(&[], false, waker),
        origins,
        shared,
        cameras: Cameras::default(),
        own_files: None,
        // The desktop's file dialog, which the platform's window shows.
        picker: true,
    }
}

/// The file of the shared files at `path` (`Music/song.mp3`), as an app
/// names it.
#[must_use]
pub fn shared_file(path: &str) -> PathBuf {
    data_folder().join("shared").join(path)
}

/// The files apps that need them share, with the folders a phone has.
fn shared_folder() -> PathBuf {
    let shared = data_folder().join("shared");
    for folder in apphost::SHARED_FOLDERS {
        if let Err(error) = std::fs::create_dir_all(shared.join(folder)) {
            eprintln!("bek-browser: {}: {error}", shared.display());
        }
    }
    shared
}

/// The desktop's settings, as a phone's Settings app reads them.
#[must_use]
pub fn system(dark: bool, language: &str) -> System {
    let about = vec![("Model".to_owned(), "bek-browser".to_owned())];
    let time_zone = time_zone().0;
    System { dark, language: language.to_owned(), about, time_zone, ..System::default() }
}

fn context(locale: &str, dark: bool, language: &str) -> Context {
    let (time_zone, utc_offset) = time_zone();
    Context {
        locale: locale.to_owned(),
        time_zone,
        utc_offset,
        fixed_millis: None,
        catalog: Vec::new(),
        system: system(dark, language),
    }
}

/// The desktop's language and region as BCP 47 (`uz-UZ`, from `LANG`'s
/// `uz_UZ.UTF-8`), and its language, one Bek apps are written in.
#[must_use]
pub fn locale() -> (String, String) {
    let named = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|variable| std::env::var(variable).ok())
        .find(|value| !value.is_empty() && value != "C" && value != "POSIX");
    let locale = named
        .map(|value| value.split(['.', '@']).next().unwrap_or_default().replace('_', "-"))
        .filter(|locale| !locale.is_empty())
        .unwrap_or_else(|| DEFAULT_LOCALE.to_owned());
    let language = locale.split('-').next().unwrap_or("en").to_lowercase();
    let language = if LANGUAGES.contains(&language.as_str()) { language } else { "en".to_owned() };
    (locale, language)
}

/// The desktop's time zone by its IANA name, and its offset now, in
/// minutes east of UTC.
fn time_zone() -> (String, i32) {
    let zone = jiff::tz::TimeZone::system();
    let name = zone.iana_name().unwrap_or("UTC").to_owned();
    let offset = zone.to_offset(jiff::Timestamp::now()).seconds() / 60;
    (name, offset)
}

/// Where the browser keeps what is its own: `$XDG_DATA_HOME/bek-browser`.
#[must_use]
pub fn data_folder() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("bek-browser")
}

/// Where the browser keeps what it can make again: `$XDG_CACHE_HOME/bek-browser`.
#[must_use]
pub fn cache_folder() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("bek-browser")
}

/// The folder an XDG `variable` names, or `under_home` in the user's home.
pub(crate) fn xdg(variable: &str, under_home: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(under_home))
}

/// The user's home folder.
pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}
