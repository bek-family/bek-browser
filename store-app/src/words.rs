//! What the store says of an app, in the device's language: its size, the
//! day it came out, what it may do.

use bek_sdk::i18n::{t, t_with};

use crate::shop::{App, Category};

/// A kilobyte, and a megabyte, in bytes.
const KILO: f64 = 1000.0;
const MEGA: f64 = 1_000_000.0;
/// The needs that have words of their own.
const NEEDS: [&str; 12] = [
    "storage",
    "network",
    "files",
    "notify",
    "camera",
    "audio",
    "location",
    "contacts",
    "telephony",
    "messaging",
    "alarm",
    "background",
];

/// `bytes` as a person reads a size: "430 KB", "18.2 MB".
#[must_use]
pub fn size(bytes: u64) -> String {
    // No app is near 2^53 bytes, where f64 loses whole numbers.
    #[allow(clippy::cast_precision_loss)]
    let bytes = bytes as f64;
    if bytes < MEGA {
        return t_with("size-kilo", &[("size", (bytes / KILO).ceil().to_string().into())]);
    }
    let tenths = format!("{:.1}", bytes / MEGA).replace('.', &t("decimal-point"));
    t_with("size-mega", &[("size", tenths.into())])
}

/// The day `date` (`2026-12-15`) is: "December 15, 2026"; as it is when it
/// is no day.
#[must_use]
pub fn day(date: &str) -> String {
    let parts: Vec<u32> = date.split('-').filter_map(|part| part.parse().ok()).collect();
    let [year, month, day] = parts[..] else {
        return date.to_owned();
    };
    let month = t_with("month", &[("month", month.into())]);
    let args = [("year", year.to_string().into()), ("month", month.into()), ("day", day.into())];
    t_with("date", &args)
}

#[must_use]
pub fn category(category: Category) -> String {
    t(&["category-", category.name()].concat())
}

/// The kind of app `app` is, or what it is about when none is told.
#[must_use]
pub fn kind(app: &App) -> String {
    app.category().map_or_else(|| app.listing.about.clone(), category)
}

/// What `need` lets `app` do: "Goes online", and where under it.
#[must_use]
pub fn need(app: &App, need: &str) -> (String, Option<String>) {
    let words = if NEEDS.contains(&need) {
        t(&["need-", need].concat())
    } else {
        t_with("need-other", &[("need", need.into())])
    };
    let sites = app.listing.network.iter().map(|site| site.trim_start_matches("https://"));
    let sites: Vec<&str> = sites.collect();
    (words, (need == "network" && !sites.is_empty()).then(|| sites.join(", ")))
}

/// The icon a need is shown by.
#[must_use]
pub fn need_icon(need: &str) -> &'static str {
    match need {
        "storage" => "storage",
        "network" => "language",
        "files" => "folder",
        "notify" => "notifications",
        "camera" => "photo_camera",
        "audio" => "volume_up",
        "location" => "location_on",
        "contacts" => "contacts",
        "telephony" => "call",
        "messaging" => "sms",
        "alarm" => "alarm",
        "background" => "schedule",
        _ => "key",
    }
}
