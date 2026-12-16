//! The browser on Android: what `crates/linux` is to GTK, this is to
//! GameActivity. The core draws its bar and its pages with Bek's engine;
//! this shows them in the activity's window, hands the core what a finger
//! and the phone's own keyboard do, and carries out what the core says —
//! through the activity's Java side (`android/` in the repository) where
//! only Java can: the clipboard, the system's language and theme, its
//! media player, its file pickers and its WebView, which shows the web's
//! pages. The store's program (`cargo xtask apk --store`) is the same
//! library in a package of its own, which begins on the store's page
//! (`shell/own.rs`).
//!
//! On the desktop it builds to nothing but what its tests try.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

mod frame;
mod layout;
mod pace;
mod picks;
mod timing;
mod touch;
mod typing;
mod web;

#[cfg(target_os = "android")]
mod gpu;
#[cfg(target_os = "android")]
mod java;
#[cfg(target_os = "android")]
mod keyboard;
#[cfg(target_os = "android")]
mod keys;
#[cfg(target_os = "android")]
mod media;
#[cfg(target_os = "android")]
mod screen;
#[cfg(target_os = "android")]
mod shell;

/// Where Android starts the browser, on a thread of its own, once the
/// activity is made.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
// android-activity's glue declares it so — Rust's ABI, the app by value —
// and calls it so.
#[allow(clippy::no_mangle_with_rust_abi, clippy::needless_pass_by_value)]
// SAFETY: the one symbol android-activity's glue looks the library up by;
// nothing else in the process is named so.
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    shell::run(&app);
}
