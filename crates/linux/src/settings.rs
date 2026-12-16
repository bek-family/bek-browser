//! The settings every window shares, carried out on what GTK and WebKit
//! share: light or dark, trackers blocked on every page, the languages
//! sites are asked for; the sites' data cleared when asked; and whether
//! the browser is the desktop's default, made so when asked.

use std::cell::RefCell;

use browser::settings::Settings;
use browser::{apps, blocking};
use desk::theme;
use gtk::{gio, glib};
use webkit::prelude::*;

use crate::shell;

/// What WebKit knows the browser's blocking rules by.
const FILTER: &str = "bek-trackers";
/// The browser's desktop entry, as installed.
const DESKTOP_ENTRY: &str = "io.github.bek_family.Browser.desktop";
/// What a default browser opens.
const WEB: [&str; 4] =
    ["x-scheme-handler/http", "x-scheme-handler/https", "text/html", "application/xhtml+xml"];

thread_local! {
    /// The settings carried out last.
    static APPLIED: RefCell<Option<Settings>> = const { RefCell::new(None) };
    /// The content filter that blocks trackers, once WebKit has compiled
    /// it.
    static BLOCKER: RefCell<Option<webkit::UserContentFilter>> = const { RefCell::new(None) };
}

/// `settings` carried out, as far as they changed since they last were.
pub fn apply(settings: &Settings) {
    let last = APPLIED.with_borrow(Clone::clone);
    if last.as_ref() == Some(settings) {
        return;
    }
    APPLIED.set(Some(settings.clone()));
    if last.as_ref().is_none_or(|last| last.look != settings.look) {
        theme::choose(settings.look);
    }
    if last.as_ref().is_none_or(|last| last.language != settings.language) {
        ask_in(settings);
    }
    if last.as_ref().is_none_or(|last| last.block_trackers != settings.block_trackers) {
        if settings.block_trackers && BLOCKER.with_borrow(Option::is_none) {
            compile_blocker();
        }
        for page in shell::all().iter().flat_map(|shell| shell.all_pages()) {
            protect(&page);
        }
    }
}

/// `page` blocking trackers, or not, as the settings say.
pub fn protect(page: &webkit::WebView) {
    let Some(scripts) = page.user_content_manager() else {
        return;
    };
    scripts.remove_filter_by_id(FILTER);
    let blocks = APPLIED.with_borrow(|applied| applied.as_ref().is_some_and(|s| s.block_trackers));
    if blocks {
        BLOCKER.with_borrow(|blocker| {
            if let Some(blocker) = blocker {
                scripts.add_filter(blocker);
            }
        });
    }
}

/// The blocking rules made WebKit's filter, then put on every page.
fn compile_blocker() {
    let folder = apps::cache_folder().join("filters");
    let store = webkit::UserContentFilterStore::new(&folder.to_string_lossy());
    let rules = glib::Bytes::from_owned(blocking::rules().into_bytes());
    store.save(FILTER, &rules, None::<&gio::Cancellable>, |made| match made {
        Ok(filter) => {
            BLOCKER.set(Some(filter));
            for page in shell::all().iter().flat_map(|shell| shell.all_pages()) {
                protect(&page);
            }
        }
        Err(error) => eprintln!("bek-browser: the blocking rules: {error}"),
    });
}

/// The sites asked for their pages in the language chosen, then English;
/// in the desktop's, when none is.
fn ask_in(settings: &Settings) {
    let Some(context) = webkit::WebContext::default() else {
        return;
    };
    let languages: Vec<String> = match &settings.language {
        Some(chosen) => vec![chosen.clone(), "en".to_owned()],
        None => desktop_languages(),
    };
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    context.set_preferred_languages(&languages);
}

/// The desktop's languages, as a site is asked for them (`uz-uz`, `en`).
fn desktop_languages() -> Vec<String> {
    let mut languages: Vec<String> = Vec::new();
    for name in glib::language_names() {
        let code =
            name.split(['.', '@']).next().unwrap_or_default().replace('_', "-").to_lowercase();
        if !code.is_empty() && code != "c" && code != "posix" && !languages.contains(&code) {
            languages.push(code);
        }
    }
    languages
}

/// Every site's cookies, storage and caches cleared.
pub fn clear_site_data() {
    let Some(data) = webkit::NetworkSession::default().and_then(|s| s.website_data_manager())
    else {
        return;
    };
    data.clear(
        webkit::WebsiteDataTypes::ALL,
        glib::TimeSpan(0),
        None::<&gio::Cancellable>,
        |done| {
            if let Err(error) = done {
                eprintln!("bek-browser: the sites' data: {error}");
            }
        },
    );
}

/// Whether the browser is the desktop's default; `None` when the
/// desktop's settings say, not the browser: it is not installed (no
/// desktop entry), or runs in Flatpak's sandbox, which cannot.
pub fn default_browser() -> Option<bool> {
    if std::env::var_os("FLATPAK_ID").is_some() {
        return None;
    }
    let ours = installed()?;
    let default = gio::AppInfo::default_for_uri_scheme("https").and_then(|app| app.id());
    Some(default.is_some_and(|default| Some(default) == ours.id()))
}

/// The browser made what the desktop opens the web with.
pub fn make_default() {
    let Some(ours) = installed() else {
        return;
    };
    for kind in WEB {
        if let Err(error) = ours.set_as_default_for_type(kind) {
            eprintln!("bek-browser: the default for {kind}: {error}");
        }
    }
}

/// The browser's desktop entry, among those installed.
fn installed() -> Option<gio::AppInfo> {
    gio::AppInfo::all().into_iter().find(|app| app.id().as_deref() == Some(DESKTOP_ENTRY))
}
