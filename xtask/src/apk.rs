//! `cargo xtask apk [--store] [--install]`: the browser built for Android —
//! the library (`crates/android`) for release by cargo-ndk, into the Gradle
//! project's `jniLibs`, then packed by Gradle (`android/`) — as
//! `target/apk/bek-browser.apk`. With `--store`, the store's program of the
//! same library, as `target/apk/bek-store.apk`. With `--install`, put on
//! the phone adb sees and started there.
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
/// The activity both programs run in, as Android knows it.
const ACTIVITY: &str = "io.github.bek_family.browser.BrowserActivity";

/// A program packed from the library: its name, its Gradle task, where
/// Gradle leaves it (under `app/build/outputs/apk`), and its package.
struct Program {
    name: &'static str,
    task: &'static str,
    packed: &'static str,
    package: &'static str,
}

const BROWSER: Program = Program {
    name: "bek-browser",
    task: "assembleBrowserDebug",
    packed: "browser/debug/app-browser-debug.apk",
    package: "io.github.bek_family.browser",
};
const STORE: Program = Program {
    name: "bek-store",
    task: "assembleStoreDebug",
    packed: "store/debug/app-store-debug.apk",
    package: "io.github.bek_family.store",
};

pub fn run(arguments: &[String]) -> Result {
    let (mut program, mut install) = (BROWSER, false);
    for argument in arguments {
        match argument.as_str() {
            "--store" => program = STORE,
            "--install" => install = true,
            _ => return Err("usage: cargo xtask apk [--store] [--install]".into()),
        }
    }
    let sdk = sdk()?;
    let ndk = ndk(&sdk)?;
    let project = root().join("android");
    let libraries = project.join("app/src/main/jniLibs");
    let library = ["ndk", "-t", ABI, "-P", API, "-o"];
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(library).arg(&libraries).args(["build", "--release", "-p", "android"]);
    status(cargo.current_dir(root()).env("ANDROID_HOME", &sdk).env("ANDROID_NDK_HOME", &ndk))?;
    let mut gradle = Command::new(project.join("gradlew"));
    // Packed anew: added to an APK it packed before, Gradle leaves the old
    // library's room in it.
    gradle.args(["--quiet", "clean", program.task]).current_dir(&project);
    status(gradle.env("ANDROID_HOME", &sdk).env("ANDROID_NDK_HOME", &ndk))?;
    let apk = root().join(format!("target/apk/{}.apk", program.name));
    fs::create_dir_all(root().join("target/apk"))?;
    fs::copy(project.join("app/build/outputs/apk").join(program.packed), &apk)?;
    println!("{}", apk.display());
    if install {
        let adb = sdk.join("platform-tools/adb");
        status(Command::new(&adb).args(["install", "-r"]).arg(&apk))?;
        let activity = format!("{}/{ACTIVITY}", program.package);
        status(Command::new(&adb).args(["shell", "am", "start", "-n", &activity]))?;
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
