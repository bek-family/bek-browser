//! `cargo xtask deb`: the browser built for release and packed as a Debian
//! package, `target/deb/bek-browser_<version>_<architecture>.deb` — the
//! program, its desktop entry, icon and metainfo (`packaging/`) — that
//! depends on the packages of the libraries it links, as this machine's
//! `dpkg` knows them, and on the oldest GTK and WebKitGTK it is built for.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::{Result, cargo, root};

/// The browser's name on the desktop: its desktop entry's, icon's and
/// metainfo's.
const ID: &str = "io.github.bek_family.Browser";
/// The oldest versions of the packages the browser needs features of:
/// GTK 4.20, WebKitGTK 2.50 (`Cargo.toml`'s `v4_20`, `v2_50`).
const OLDEST: [(&str, &str); 4] = [
    ("libgtk-4-1", "4.20"),
    ("libwebkitgtk-6.0-4", "2.50"),
    ("libjavascriptcoregtk-6.0-1", "2.50"),
    ("libglib2.0-0t64", "2.80"),
];

pub fn run() -> Result {
    cargo(&["build", "--release", "-q", "-p", "bek-browser"])?;
    let program = root().join("target/release/bek-browser");
    let version = version()?;
    let architecture = output("dpkg", &["--print-architecture"])?;
    let stage = root().join("target/deb/stage");
    staged(&program, &stage)?;
    let control = control(&version, &architecture, &depends(&program)?, &installed_size(&stage)?);
    fs::create_dir_all(stage.join("DEBIAN"))?;
    fs::write(stage.join("DEBIAN/control"), control)?;
    let out = root().join(format!("target/deb/bek-browser_{version}_{architecture}.deb"));
    let status = Command::new("dpkg-deb")
        .args(["--build", "--root-owner-group", "-Zxz"])
        .arg(&stage)
        .arg(&out)
        .status()?;
    if !status.success() {
        return Err(format!("dpkg-deb: {status}").into());
    }
    println!("{}", out.display());
    Ok(())
}

/// The package's files put in `stage` where they are installed, each as
/// Debian's packages have it, whatever the umask here.
fn staged(program: &Path, stage: &Path) -> Result {
    let _ = fs::remove_dir_all(stage);
    let packaging = root().join("packaging");
    let files = [
        (program.to_path_buf(), "usr/bin/bek-browser".to_owned()),
        (packaging.join(format!("{ID}.desktop")), format!("usr/share/applications/{ID}.desktop")),
        (
            packaging.join(format!("{ID}.svg")),
            format!("usr/share/icons/hicolor/scalable/apps/{ID}.svg"),
        ),
        (
            packaging.join(format!("{ID}.metainfo.xml")),
            format!("usr/share/metainfo/{ID}.metainfo.xml"),
        ),
        (root().join("LICENSE"), "usr/share/doc/bek-browser/copyright".to_owned()),
    ];
    for (from, to) in &files {
        let to = stage.join(to);
        fs::create_dir_all(to.parent().ok_or("a file of no folder")?)?;
        fs::copy(from, &to)?;
    }
    let status = Command::new("chmod").args(["-R", "u=rwX,go=rX"]).arg(stage).status()?;
    if status.success() { Ok(()) } else { Err(format!("chmod: {status}").into()) }
}

/// What plays the apps' songs and videos, which `GStreamer` finds as it
/// plays them: its elements (`playbin`, `videoconvert`, `appsink`), MP4,
/// MP3 and the common codecs.
const RECOMMENDS: &str = "gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-libav";

fn control(version: &str, architecture: &str, depends: &str, size: &str) -> String {
    format!(
        "Package: bek-browser\n\
         Version: {version}\n\
         Architecture: {architecture}\n\
         Maintainer: bek-family <bek-family@users.noreply.github.com>\n\
         Installed-Size: {size}\n\
         Depends: {depends}\n\
         Recommends: {RECOMMENDS}\n\
         Section: web\n\
         Priority: optional\n\
         Homepage: https://github.com/bek-family/bek-browser\n\
         Description: browser for the web and for Bek apps\n \
         The web through WebKitGTK, and Bek apps — WebAssembly components\n \
         drawn by the browser's own engine, each permission declared and\n \
         granted — from a signed store.\n"
    )
}

/// The packages of the libraries `program` links itself (not those they
/// link), each at the oldest version it needs: C's library by the newest
/// of its symbols used.
fn depends(program: &Path) -> Result<String> {
    let program_name = program.to_string_lossy();
    let headers = output("objdump", &["-p", &program_name])?;
    let needed: Vec<&str> = headers
        .lines()
        .filter_map(|line| line.trim().strip_prefix("NEEDED"))
        .map(str::trim)
        .collect();
    let mut packages: Vec<String> = Vec::new();
    for line in output("ldd", &[&program_name])?.lines() {
        let (name, rest) = line.split_once("=>").unwrap_or((line, ""));
        let path = rest.split_whitespace().next().filter(|_| needed.contains(&name.trim()));
        let Some(path) = path else {
            continue;
        };
        let owner = output("dpkg", &["-S", path]).or_else(|_| {
            let real = fs::canonicalize(path)?;
            output("dpkg", &["-S", &real.to_string_lossy()])
        })?;
        let package = owner.split(':').next().unwrap_or_default().trim().to_owned();
        if !package.is_empty() && !packages.contains(&package) {
            packages.push(package);
        }
    }
    let glibc = newest_glibc(program)?;
    let depends: Vec<String> = packages
        .iter()
        .map(|package| match (package.as_str(), OLDEST.iter().find(|(name, _)| name == package)) {
            ("libc6", _) => format!("libc6 (>= {glibc})"),
            (_, Some((_, oldest))) => format!("{package} (>= {oldest})"),
            _ => package.clone(),
        })
        .collect();
    Ok(depends.join(", "))
}

/// The newest version of C's library whose symbols `program` uses.
fn newest_glibc(program: &Path) -> Result<String> {
    let symbols = output("objdump", &["-T", &program.to_string_lossy()])?;
    let mut newest: Vec<u32> = Vec::new();
    for found in symbols.split("GLIBC_").skip(1) {
        let version: Vec<u32> = found
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()
            .unwrap_or_default()
            .split('.')
            .filter_map(|part| part.parse().ok())
            .collect();
        newest = newest.max(version);
    }
    Ok(newest.iter().map(u32::to_string).collect::<Vec<_>>().join("."))
}

/// How much the package takes once installed, in KiB.
fn installed_size(stage: &Path) -> Result<String> {
    let used = output("du", &["-sk", &stage.to_string_lossy()])?;
    Ok(used.split_whitespace().next().unwrap_or("0").to_owned())
}

/// The workspace's version, as `Cargo.toml` says it.
fn version() -> Result<String> {
    let manifest = fs::read_to_string(root().join("Cargo.toml"))?;
    let line = manifest.lines().find(|line| line.starts_with("version = ")).ok_or("no version")?;
    Ok(line.trim_start_matches("version = ").trim_matches('"').to_owned())
}

/// What `program` writes, trimmed: an error when it fails.
fn output(program: &str, arguments: &[&str]) -> Result<String> {
    let output = Command::new(program).args(arguments).output()?;
    if !output.status.success() {
        return Err(format!("{program} {}: {}", arguments.join(" "), output.status).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
