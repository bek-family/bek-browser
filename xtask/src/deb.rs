//! `cargo xtask deb [--store]`: the browser, or the store, built for
//! release and packed as a Debian package,
//! `target/deb/<name>_<version>_<architecture>.deb` — the program, its
//! desktop entry, icon and metainfo (`packaging/`) — that depends on the packages of the libraries it links, as this machine's
//! `dpkg` knows them, and on the oldest GTK and WebKitGTK it is built for.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::product::Product;
use crate::{Result, released, root};

/// The oldest versions of the packages the programs need features of:
/// GTK 4.20, WebKitGTK 2.50 (`Cargo.toml`'s `v4_20`, `v2_50`).
const OLDEST: [(&str, &str); 4] = [
    ("libgtk-4-1", "4.20"),
    ("libwebkitgtk-6.0-4", "2.50"),
    ("libjavascriptcoregtk-6.0-1", "2.50"),
    ("libglib2.0-0t64", "2.80"),
];

pub fn run(arguments: &[String]) -> Result {
    let product = Product::named(arguments)?;
    let name = product.name;
    let mut build = Command::new(env!("CARGO"));
    build.args(["build", "--release", "-q", "-p", name]).current_dir(root());
    let status = released(&mut build).status()?;
    if !status.success() {
        return Err(format!("cargo build: {status}").into());
    }
    let program = root().join("target/release").join(name);
    let version = product.version()?;
    let architecture = output("dpkg", &["--print-architecture"])?;
    let stage = root().join("target/deb/stage");
    staged(product, &program, &stage)?;
    let links = (depends(&program)?, installed_size(&stage)?);
    let control = control(product, (&version, &architecture), &links);
    fs::create_dir_all(stage.join("DEBIAN"))?;
    fs::write(stage.join("DEBIAN/control"), control)?;
    let out = root().join(format!("target/deb/{name}_{version}_{architecture}.deb"));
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
fn staged(product: &Product, program: &Path, stage: &Path) -> Result {
    let _ = fs::remove_dir_all(stage);
    let packaging = root().join("packaging");
    let (id, name) = (product.id, product.name);
    let files = [
        (program.to_path_buf(), format!("usr/bin/{name}")),
        (packaging.join(format!("{id}.desktop")), format!("usr/share/applications/{id}.desktop")),
        (
            packaging.join(format!("{id}.svg")),
            format!("usr/share/icons/hicolor/scalable/apps/{id}.svg"),
        ),
        (
            packaging.join(format!("{id}.metainfo.xml")),
            format!("usr/share/metainfo/{id}.metainfo.xml"),
        ),
        (root().join("LICENSE"), format!("usr/share/doc/{name}/copyright")),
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

/// The package's control file: `product`'s at a version for an
/// architecture, and what its program `links`, with its size installed.
fn control(
    product: &Product,
    (version, architecture): (&str, &str),
    (depends, size): &(String, String),
) -> String {
    let Product { name, section, homepage, summary, about, .. } = product;
    let about = about.join("\n ");
    format!(
        "Package: {name}\n\
         Version: {version}\n\
         Architecture: {architecture}\n\
         Maintainer: bek-family <bek-family@users.noreply.github.com>\n\
         Installed-Size: {size}\n\
         Depends: {depends}\n\
         Recommends: {RECOMMENDS}\n\
         Section: {section}\n\
         Priority: optional\n\
         Homepage: {homepage}\n\
         Description: {summary}\n {about}\n"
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

/// What `program` writes, trimmed: an error when it fails.
fn output(program: &str, arguments: &[&str]) -> Result<String> {
    let output = Command::new(program).args(arguments).output()?;
    if !output.status.success() {
        return Err(format!("{program} {}: {}", arguments.join(" "), output.status).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
