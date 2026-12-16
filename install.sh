#!/bin/sh
# bek-browser — or, with --store, Bek Store apart from it — built from this
# checkout and installed.
#
#   ./install.sh                  for you alone, in ~/.local: no sudo
#   ./install.sh --prefix DIR     in DIR/bin and DIR/share instead
#   ./install.sh --deb            as a Debian package, for everyone (sudo apt)
#   ./install.sh --uninstall      what ./install.sh installed, removed
#   ./install.sh --store …        any of these, of the store
#
# It needs Rust (rustup: https://rustup.rs) and GTK 4.20+ and WebKitGTK 6.0
# 2.50+ (the browser alone) with their development files:
#   sudo apt install libgtk-4-dev libwebkitgtk-6.0-dev libgstreamer-plugins-base1.0-dev
# What the browser keeps of yours (~/.local/share/bek-browser,
# ~/.config/bek-browser) is never touched.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
program=bek-browser
id=io.github.bek_family.Browser
prefix=$HOME/.local
mode=local

while [ $# -gt 0 ]; do
    case $1 in
        --prefix) prefix=${2:?--prefix names a folder}; shift ;;
        --deb) mode=deb ;;
        --store) program=bek-store id=io.github.bek_family.Store ;;
        --uninstall) mode=uninstall ;;
        -h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "install.sh: no option $1 (--help says them)" >&2; exit 1 ;;
    esac
    shift
done

bin=$prefix/bin
share=$prefix/share

# The files a local install puts in place.
installed() {
    echo "$bin/$program"
    echo "$share/applications/$id.desktop"
    echo "$share/icons/hicolor/scalable/apps/$id.svg"
    echo "$share/metainfo/$id.metainfo.xml"
}

# The desktop told of the apps and icons in $share.
refresh() {
    if command -v update-desktop-database >/dev/null; then
        update-desktop-database -q "$share/applications" || true
    fi
    if command -v gtk-update-icon-cache >/dev/null && [ -f "$share/icons/hicolor/index.theme" ]; then
        gtk-update-icon-cache -q -t "$share/icons/hicolor" || true
    fi
}

uninstall() {
    for file in $(installed); do
        if [ -e "$file" ]; then
            rm -f "$file"
            echo "removed $file"
        fi
    done
    refresh
}

# What the build needs, said before it starts: cargo, and GTK's,
# WebKitGTK's and GStreamer's development files — the system's, or those
# unpacked into ~/.local/bek-tools/gtkdev.
check() {
    if ! command -v cargo >/dev/null; then
        echo "install.sh: Rust is missing: https://rustup.rs" >&2
        exit 1
    fi
    needed="gtk4 >= 4.20 gstreamer-app-1.0 gstreamer-video-1.0"
    if [ "$program" = bek-browser ]; then needed="$needed webkitgtk-6.0 >= 2.50"; fi
    if ! pkg-config --exists $needed 2>/dev/null; then
        unpacked=$HOME/.local/bek-tools/gtkdev/root/usr/lib/x86_64-linux-gnu/pkgconfig
        if [ -d "$unpacked" ]; then
            PKG_CONFIG_PATH=$unpacked${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}
            export PKG_CONFIG_PATH
        else
            echo "install.sh: GTK 4.20+, WebKitGTK 6.0 2.50+ and GStreamer development files are missing:" >&2
            echo "  sudo apt install libgtk-4-dev libwebkitgtk-6.0-dev libgstreamer-plugins-base1.0-dev" >&2
            exit 1
        fi
    fi
}

case $mode in
    uninstall)
        uninstall
        if dpkg -s "$program" >/dev/null 2>&1; then
            echo "The Debian package is installed too: sudo apt remove $program"
        fi
        exit 0
        ;;
    deb)
        check
        cd "$here"
        manifest=Cargo.toml
        if [ "$program" = bek-store ]; then
            cargo xtask deb --store
            manifest=crates/bek-store/Cargo.toml
        else
            cargo xtask deb
        fi
        version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$manifest" | head -n 1)
        package=$here/target/deb/${program}_${version}_$(dpkg --print-architecture).deb
        # A local install would stand in front of the package's.
        uninstall
        sudo apt install -y "$package"
        echo "$program $version installed; sudo apt remove $program removes it."
        exit 0
        ;;
esac

check
cd "$here"
echo "Building $program for release (a few minutes the first time)…"
cargo build --release --locked -q -p "$program"
install -Dm755 "target/release/$program" "$bin/$program"
# The menu starts it by its full path: a desktop session's PATH may not
# hold $bin.
sed -e "s|^Exec=$program|Exec=$bin/$program|" \
    -e "/^\[Desktop Entry\]/a TryExec=$bin/$program" \
    "packaging/$id.desktop" > "$here/target/$id.desktop"
install -Dm644 "$here/target/$id.desktop" "$share/applications/$id.desktop"
install -Dm644 "packaging/$id.svg" "$share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "packaging/$id.metainfo.xml" "$share/metainfo/$id.metainfo.xml"
refresh
echo "$program installed in $prefix:"
installed | sed 's/^/  /'
case :$PATH: in
    *:"$bin":*) echo "Start it from the menu, or with: $program" ;;
    *) echo "Start it from the menu, or with: $bin/$program" ;;
esac
if [ "$program" = bek-browser ]; then
    echo "Settings → About makes it the default browser. ./install.sh --uninstall removes it."
else
    echo "./install.sh --store --uninstall removes it."
fi
