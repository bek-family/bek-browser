//! `cargo xtask apk [--install]`: the browser built for Android — the
//! library (`crates/android`) for release by cargo-ndk, into the Gradle
//! project's `jniLibs`, then packed by Gradle (`android/`) — as
//! `target/apk/bek-browser.apk`. With `--install`, put on the phone adb
//! sees and started there.
//!
//! Needs the Android SDK (`ANDROID_HOME`, else `~/Android/Sdk`) with an
//! NDK in it (`ANDROID_NDK_HOME`, else its newest), `cargo-ndk`, a JDK, and
//! Rust's `aarch64-linux-android` target.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Result, root};

/// The phones built for: 64-bit ARM, every phone of the last years.
const ABI: &str = "arm64-v8a";
/// The oldest Android the browser runs on (Android 9), as the manifest's
/// `minSdk` says.
const API: &str = "28";
/// The app, and its activity, as Android knows them.
const ACTIVITY: &str = "io.github.bek_family.browser/.BrowserActivity";

pub fn run(arguments: &[String]) -> Result {
    let install = match arguments {
        [] => false,
        [flag] if flag == "--install" => true,
        _ => return Err("usage: cargo xtask apk [--install]".into()),
    };
    let sdk = sdk()?;
    let ndk = ndk(&sdk)?;
    let project = root().join("android");
    let libraries = project.join("app/src/main/jniLibs");
    let library = ["ndk", "-t", ABI, "-P", API, "-o"];
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(library).arg(&libraries).args(["build", "--release", "-p", "android"]);
    status(cargo.current_dir(root()).env("ANDROID_HOME", &sdk).env("ANDROID_NDK_HOME", &ndk))?;
    let mut gradle = Command::new(project.join("gradlew"));
    gradle.args(["--quiet", "assembleDebug"]).current_dir(&project);
    status(gradle.env("ANDROID_HOME", &sdk).env("ANDROID_NDK_HOME", &ndk))?;
    let apk = root().join("target/apk/bek-browser.apk");
    fs::create_dir_all(root().join("target/apk"))?;
    fs::copy(project.join("app/build/outputs/apk/debug/app-debug.apk"), &apk)?;
    println!("{}", apk.display());
    if install {
        let adb = sdk.join("platform-tools/adb");
        status(Command::new(&adb).args(["install", "-r"]).arg(&apk))?;
        status(Command::new(&adb).args(["shell", "am", "start", "-n", ACTIVITY]))?;
    }
    Ok(())
}

/// The Android SDK.
fn sdk() -> Result<PathBuf> {
    let named = std::env::var_os("ANDROID_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(|home| Path::new(&home).join("Android/Sdk"));
    named
        .or(home)
        .filter(|sdk| sdk.is_dir())
        .ok_or_else(|| "no Android SDK: set ANDROID_HOME".into())
}

/// The NDK named, else the SDK's newest.
fn ndk(sdk: &Path) -> Result<PathBuf> {
    if let Some(named) = std::env::var_os("ANDROID_NDK_HOME") {
        return Ok(named.into());
    }
    let mut versions: Vec<PathBuf> =
        fs::read_dir(sdk.join("ndk"))?.flatten().map(|entry| entry.path()).collect();
    versions.sort_by_key(|path| version_of(path));
    versions.pop().ok_or_else(|| format!("no NDK in {}", sdk.join("ndk").display()).into())
}

/// An NDK's folder's version, numbers compared as numbers.
fn version_of(path: &Path) -> Vec<u32> {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    name.split('.').filter_map(|part| part.parse().ok()).collect()
}

fn status(command: &mut Command) -> Result {
    let done = command.status()?;
    if done.success() { Ok(()) } else { Err(format!("{command:?}: {done}").into()) }
}
