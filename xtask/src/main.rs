//! The repository's own commands:
//!
//! - `cargo xtask check`: formatting, clippy (pedantic, warnings refused)
//!   and the unit tests; what must pass before a commit.
//! - `cargo xtask run [address…]`: the browser, built and opened.
//! - `cargo xtask shot [address,…] [out.png] [theme]`: the browser opened
//!   under Xvfb, a tab for each address (a local test page when none is
//!   given), in the theme (light when none is given, so shots match on
//!   every desktop), its window saved as a PNG once the pages have loaded.
//! - `cargo xtask try [--theme T] [--open a,b] step…`: the browser driven
//!   under Xvfb with xdotool's clicks and keys, its window saved between
//!   the steps (`drive.rs` lists them); `--store` drives the store.
//! - `cargo xtask store-app`: the store's app (`store-app/`) built with
//!   bek-app (`BEK_APP`, else the one on the path) and put where the core
//!   carries it from.
//! - `cargo xtask deb [--store]`: the browser, or the store apart from it,
//!   built for release and packed as a Debian package in `target/deb`.
//! - `cargo xtask flatpak [--store]`: the browser, or the store, built as a
//!   Flatpak, offline, and bundled in `target/flatpak`.
//! - `cargo xtask apk [--store] [--release] [--install]`: the browser, or the store,
//!   built for Android as an APK in `target/apk`; installed on the phone adb
//!   sees and started.

mod apk;
mod deb;
mod drive;
mod flatpak;
mod product;
mod serve;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub(crate) type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// The page a shot opens when none is named: local, so it needs no
/// internet.
const TEST_PAGE: &str = "tests/pages/hello.html";
/// Where a shot is saved when no file is named.
const SHOT: &str = "target/shot.png";
/// The theme a shot is taken in when none is named.
const SHOT_THEME: &str = "light";
/// The screen Xvfb gives the browser: larger than its window.
const SCREEN: &str = "1440x900x24";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result =
        match arguments.first().map(String::as_str) {
            Some("check") => check(),
            Some("run") => run(&arguments[1..]),
            Some("shot") => shot(&arguments[1..]),
            Some("try") => drive::run(&arguments[1..]),
            Some("store-app") => store_app(),
            Some("deb") => deb::run(&arguments[1..]),
            Some("flatpak") => flatpak::run(&arguments[1..]),
            Some("apk") => apk::run(&arguments[1..]),
            _ => Err("usage: cargo xtask check | run [address] | shot [address] [out.png] [theme] | try … | store-app | deb [--store] | flatpak [--store] | apk [--store] [--release] [--install]"
                .into()),
        };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

fn check() -> Result {
    cargo(&["fmt", "--all", "--check"])?;
    cargo(&["clippy", "--workspace", "--all-targets", "-q", "--", "-D", "warnings"])?;
    cargo(&["test", "--workspace", "-q"])
}

/// The store's app built, and put in the core's `assets`.
fn store_app() -> Result {
    let folder = root().join("store-app");
    let bek_app = std::env::var_os("BEK_APP").unwrap_or_else(|| "bek-app".into());
    let mut command = Command::new(&bek_app);
    let status = released(command.arg("build").current_dir(&folder)).status();
    let status = status
        .map_err(|error| format!("bek-app: {error} (cargo install it: store-app/README.md)"))?;
    if !status.success() {
        return Err(format!("bek-app build: {status}").into());
    }
    let built = folder.join("target/bek/bek-store.wasm");
    std::fs::copy(&built, root().join("crates/browser/assets/store.wasm"))?;
    Ok(())
}

fn run(arguments: &[String]) -> Result {
    let mut command = vec!["run", "-q", "-p", "bek-browser", "--"];
    command.extend(arguments.iter().map(String::as_str));
    cargo(&command)
}

fn shot(arguments: &[String]) -> Result {
    let addresses = arguments.first().map_or(TEST_PAGE, String::as_str).split(',');
    let out = PathBuf::from(arguments.get(1).map_or(SHOT, String::as_str));
    let theme = arguments.get(2).map_or(SHOT_THEME, String::as_str);
    cargo(&["build", "-q", "-p", "bek-browser"])?;
    let browser = root().join("target/debug/bek-browser");
    // A display of its own, and a session bus of its own, so a shot neither
    // shows on the desktop nor reaches a browser already running there.
    let status = Command::new("xvfb-run")
        .args(["-a", "-s", &format!("-screen 0 {SCREEN}")])
        .args(["dbus-run-session", "--"])
        .arg(browser)
        .args(addresses)
        .arg("--shot")
        .arg(&out)
        .args(["--theme", theme])
        .env("GDK_BACKEND", "x11")
        .status()
        .map_err(|error| format!("xvfb-run: {error} (Xvfb is in the xvfb package)"))?;
    if !status.success() {
        return Err(format!("the browser ended with {status}").into());
    }
    println!("{}", out.display());
    Ok(())
}

/// `cargo` run with `arguments` in the repository.
pub(crate) fn cargo(arguments: &[&str]) -> Result {
    let status = Command::new(env!("CARGO")).args(arguments).current_dir(root()).status()?;
    if status.success() { Ok(()) } else { Err(format!("cargo {}: {status}", arguments[0]).into()) }
}

/// `command`, a build of what others are given, told to name the sources
/// from `~`: a panic says its file, and whose computer built the program is
/// nobody's matter.
pub(crate) fn released(command: &mut Command) -> &mut Command {
    if let Some(home) = std::env::var_os("HOME") {
        let mut flag = std::ffi::OsString::from("--remap-path-prefix=");
        flag.push(home);
        flag.push("=~");
        command.env("CARGO_ENCODED_RUSTFLAGS", flag);
    }
    command
}

/// The repository: the folder above this crate's.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the repository").into()
}
