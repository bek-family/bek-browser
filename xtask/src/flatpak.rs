//! `cargo xtask flatpak [--store]`: the browser, or the store, built as a
//! Flatpak from `packaging/flatpak`, offline — the workspace's crates
//! vendored into `target/flatpak/vendor` first — and bundled as
//! `target/flatpak/<name>.flatpak`. Needs flatpak-builder
//! (`org.flatpak.Builder`), GNOME's SDK and the Rust extension, from
//! Flathub.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::product::Product;
use crate::{Result, root};

/// Flathub, whose GNOME runtime the bundle runs on.
const RUNTIME_REPO: &str = "--runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo";

pub fn run(arguments: &[String]) -> Result {
    let product = Product::named(arguments)?;
    let (name, id) = (product.name, product.id);
    let out = root().join("target/flatpak");
    vendor(name, &out)?;
    let manifest = root().join(format!("packaging/flatpak/{id}.yml"));
    run_tool(
        "flatpak",
        // No documents portal: the build reads the repository where it is.
        &["run", "--no-documents-portal", "org.flatpak.Builder", "--user", "--force-clean"],
        &[
            "--disable-rofiles-fuse".to_owned(),
            format!("--jobs={}", jobs()),
            format!("--repo={}", out.join("repo").display()),
            format!("--state-dir={}", out.join("state").display()),
            out.join("build").join(name).display().to_string(),
            manifest.display().to_string(),
        ],
    )?;
    let bundle = out.join(format!("{name}.flatpak"));
    // Where the runtime comes from, for a machine that has not got it:
    // `flatpak install` offers to add Flathub.
    run_tool(
        "flatpak",
        &["build-bundle", RUNTIME_REPO],
        &[out.join("repo").display().to_string(), bundle.display().to_string(), id.to_owned()],
    )?;
    println!("{}", bundle.display());
    Ok(())
}

/// How many of the build's jobs run at once: a quarter of the processors,
/// as the release build optimizes each crate whole (LTO, one codegen
/// unit), each job holding a lot of memory.
fn jobs() -> usize {
    std::thread::available_parallelism().map_or(1, |count| (count.get() / 4).max(1))
}

/// The crates vendored into `out`'s `vendor`, and cargo's configuration
/// to build from them where the build of `name`'s module finds them.
fn vendor(name: &str, out: &Path) -> Result {
    let _ = fs::remove_dir_all(out.join("vendor"));
    fs::create_dir_all(out)?;
    let vendored = Command::new(env!("CARGO"))
        .args(["vendor", "--locked", "--versioned-dirs"])
        .arg(out.join("vendor"))
        .current_dir(root())
        .output()?;
    if !vendored.status.success() {
        return Err(format!("cargo vendor: {}", String::from_utf8_lossy(&vendored.stderr)).into());
    }
    let config = String::from_utf8(vendored.stdout)?;
    let config: Vec<String> = config
        .lines()
        .map(|line| {
            if line.starts_with("directory = ") {
                format!("directory = \"/run/build/{name}/vendor\"")
            } else {
                line.to_owned()
            }
        })
        .collect();
    fs::write(out.join("cargo-config.toml"), config.join("\n") + "\n")?;
    Ok(())
}

fn run_tool(program: &str, first: &[&str], rest: &[String]) -> Result {
    let status = Command::new(program).args(first).args(rest).current_dir(root()).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} {}: {status}", first.join(" ")).into())
    }
}
