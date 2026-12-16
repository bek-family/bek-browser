# bek-browser

A desktop browser for two kinds of pages: the web as it is, and **Bek apps** —
WebAssembly components that open from a link like a site, but are drawn by
the browser's own engine, with no JavaScript, in a sandbox whose every
permission is declared and granted. Linux and Android; Windows later.

```
┌ window ───────────────────────────────────────────────────┐
│ bar: tabs, address, ← → ⟳ — a page of Bek's own engine    │
├───────────────────────────────────────────────────────────┤
│ the page, each tab in its own engine:                      │
│   https://…            → WebKitGTK                          │
│   .wasm, bek://, store → wasmtime + bek-dom + bek-render    │
└───────────────────────────────────────────────────────────┘
```

The bar is written in markup and CSS (`crates/browser/ui/`) and drawn by the
same engine that draws Bek apps ([bek-sdk](https://github.com/bek-family/bek-sdk)'s
`page` and `render`, over [bek-host](https://github.com/bek-family/bek-host)'s
element tree), so it looks the same on every platform. Apps are written in
any language that builds a WebAssembly component — Rust, C, Python, C# —
with bek-sdk's `bek-app`.

## Status

Early. Sprints B0–B2 are done: a GTK 4 window whose title bar is the bar
drawn by Bek's engine — tabs (opened, switched, dragged, closed), an
address field of its own (caret, selection, clipboard, input methods),
Back, Forward, Reload, the window's buttons where the desktop puts them,
and the usual shortcuts — over a WebKitGTK page a tab, in the desktop's
light or dark theme. Pages behave as in any browser: site icons, links
and `window.open` in new tabs, find in page, zoom, printing, downloads,
permission questions, untrusted certificates, error pages, developer
tools, and a menu — the bar's rows and popups drawn by Bek's engine too.
B3 is done too: an address that is a Bek app's component (a `.wasm` file or
URL) opens the app in its tab — compiled on a thread of its own, cached,
run as the phone runs it, in a column as wide as the phone's page — and
everything is drawn at the screen's density and the tab's zoom. B4 brought
the store and the start page; B5 the rest of a browser: history and
suggestions in the address field, bookmarks, sessions restored, private
windows, trackers blocked, and settings — the search engine, light or dark,
the language of the browser's own pages (English, Uzbek, Russian), what a
start opens, and clearing history and sites' data. B6 packed it: a `.deb`
and a Flatpak, a desktop entry and an icon, one browser that takes the
links other programs open, the default browser when asked, and a check for
newer releases. Since then: apps open from any site's address or link, and
go on the desktop in windows of their own. B8 put it on Android phones:
the same core, shown in a GameActivity, the web in a WebView a tab, apps
from the store with the phone's own keyboard, its pickers and its player.
How to use it:
[`docs/guide.md`](docs/guide.md). The plan and the sprints are in Uzbek:
[`docs/plan.md`](docs/plan.md), [`docs/sprints.md`](docs/sprints.md).

| Sprint | What |
|---|---|
| B0 | Foundation: the window, the bar, the web view, shots — **done** |
| B1 | The bar: tabs, the address field, buttons, keys — **done** |
| B2 | Web tabs: titles, icons, downloads, permissions, find, zoom, the menu — **done** |
| B3 | Bek app tabs; HiDPI and zoom — **done** |
| B4 | The store and the start page — **done** |
| B5 | History, bookmarks, sessions, settings, private windows, blocking — **done** |
| B6 | Packages: `.deb`, Flatpak; the default browser; updates; the guide — **done** |
| B7 | Windows |
| B8 | Android, a browser among the phone's apps — **done** |

## Installing

The packages are on the
[releases page](https://github.com/bek-family/bek-browser/releases):

```sh
sudo apt install ./bek-browser_0.1.1_amd64.deb      # Debian 14, Ubuntu 26.04
flatpak install --user bek-browser-0.1.1.flatpak    # any distribution
```

The `.deb` needs GTK 4.20, WebKitGTK 2.50 and glibc 2.43 or newer; older
systems take the Flatpak, which runs on GNOME's runtime 50 from Flathub.
From this checkout:

```sh
./install.sh                                     # in ~/.local, no sudo
./install.sh --deb                               # as a Debian package
```

`cargo xtask deb` and `cargo xtask flatpak` build the packages (below).
On Android 9 or newer, from this checkout with a phone adb sees:

```sh
cargo xtask apk --install                        # build, install, start
```

Bek Store, the store apart from the browser, is released for Linux and
Android in [bek-family/store](https://github.com/bek-family/store/releases).

The guide says the rest: [`docs/guide.md`](docs/guide.md).

## The store

A new tab opens on the start page (`bek://start`): the apps installed, and
what the store offers. The store is a repository as the phone reads it — an
`index.json` signed by the repository's key (`index.sig`, Ed25519), each
package beside it, signed by its publisher. It is bek-family's
([bek-family/store](https://github.com/bek-family/store): the phone's apps,
built from their repositories) unless `~/.config/bek-browser/repository`
(or the file `BEK_BROWSER_REPOSITORY` names) names another:

```
url: https://example.com/repository
key: <the repository's public key, in hexadecimal>
```

An app is installed only as the index lists it — its size, SHA-256,
publisher and manifest — kept in `~/.local/share/bek-browser/packages`, and
opened as `bek://<name>`; its own page says what it may do, each a switch.
A site names its own app with `<link rel="bek-app" href="…wasm">`, and the
address field offers to open it; a link to an app's component, or a server
answering with one (`application/wasm`), opens the app instead of
downloading it.

Any app may ask the person for a file (bek-sdk's `pick`): the desktop's
own file dialog opens — the portal's, in a Flatpak — and the app gets the
file they pick, or saves where they pick; nothing else of the computer.

An app — installed, or opened from any address — can be put among the
desktop's apps (**Add to desktop**, in the menu or on its page): an entry in
`~/.local/share/applications` with its own icon, which opens it in a window
of its own, apart from the browser's (`bek-browser --app <name or address>`),
named as its entry so that the desktop shows it as that app.

## What the browser keeps

Every window shares one profile, in `~/.local/share/bek-browser`: the sites
visited (`history.json`), the bookmarks (`bookmarks.json`), the tabs left
open in each window (`session.json`), cookies (`cookies.sqlite`) and what
sites store; and the settings, in `~/.config/bek-browser/settings.json`,
which the settings page (`bek://settings`, in the menu) sets. A private
window (Ctrl+Shift+N) keeps none of it: its pages have a network session of
their own, in memory, gone when it closes. Trackers and ads are blocked by
WebKit's content filter, from the hosts in `crates/browser/src/blocking.rs`,
unless the settings say otherwise.

## Building

Rust 1.99.1 (`rust-toolchain.toml`), and GTK 4.20+, WebKitGTK 6.0
(2.50+) and GStreamer (which plays apps' songs and videos) with their
development files:

```sh
sudo apt install libgtk-4-dev libwebkitgtk-6.0-dev libgstreamer-plugins-base1.0-dev   # Debian, Ubuntu 26.04
cargo xtask run https://example.com                  # build and open
cargo xtask check                                    # fmt, clippy, tests
cargo xtask shot [address,…] [out.png] [theme]       # under Xvfb, to a PNG
cargo xtask try --open a.html "click 600 64" "type bek.uz" "key Return" "shot x"
cargo xtask deb                                      # target/deb/bek-browser_<version>_<arch>.deb
cargo xtask flatpak                                  # target/flatpak/bek-browser.flatpak
cargo xtask apk [--store] [--release] [--install]    # target/apk/bek-browser.apk
```

`cargo xtask deb` builds for release and packs a Debian package that
depends on the packages of the libraries the browser links, as this
machine's `dpkg` knows them (GTK 4.20 and WebKitGTK 2.50 at least). With
`--store`, it packs the store instead; so do `cargo xtask flatpak` and
`./install.sh`, and `cargo xtask try` drives it.
`cargo xtask flatpak` vendors the crates into `target/flatpak` and builds
`packaging/flatpak` offline with flatpak-builder on GNOME's runtime 50;
it needs `flatpak install --user flathub org.flatpak.Builder org.gnome.Sdk//50
org.freedesktop.Sdk.Extension.rust-stable//25.08`.

`cargo xtask apk` builds `crates/android` for release with cargo-ndk
(64-bit ARM, Android 9 and later) into `android/`'s `jniLibs`, then the
APK with Gradle; `--install` puts it on the phone adb sees and starts it.
It needs the Android SDK (`ANDROID_HOME`, else `~/Android/Sdk`) with an NDK,
`cargo install cargo-ndk`, a JDK and `rustup target add
aarch64-linux-android`. With `--release` the APK is signed by bek-family's
key (`BEK_ANDROID_KEY`, else `~/.config/bek-family/keys/android.properties`),
as every later version must be.

`cargo xtask try` drives the browser under Xvfb with xdotool — clicks,
drags, keys, typing — and saves its window, popups included, between the
steps (`target/try/NAME.png`), in the shots' pixels (the bar's top left is
0 0). With `--serve`, `tests` is served over HTTP for the run and
`{server}` in `--open` names it (`{server}/pages/b2.html`,
`{server}/apps/counter.wasm`): downloads, site icons and apps fetched over
the network are tried there. The browser keeps its data in `target/try`,
emptied for each run unless `--keep` keeps the last run's; `--private`
opens a private window.

`bek-browser [address…] [--private] [--theme system|light|dark]
[--shot out.png] [--shots folder]`: a tab for each address — a URI, a file,
a host (`example.com` opens over HTTPS, `localhost:8000` over HTTP) or
words to search for; with none, the tabs left open last time (or the start
page, as the settings say). `--private` opens a private window. With `--shot`, the window is saved as a PNG once the pages have
loaded, and the browser ends; with `--shots`, into the folder each time
SIGUSR1 comes. Shots are taken under X: `cargo xtask shot` runs the browser
under Xvfb on a local test page, so it needs no internet and shows nothing
on the desktop.

## Layout

| Path | What |
|---|---|
| `crates/browser` | The browser's logic, apart from any window: tabs, the bar, the field, keys, addresses, the store, history, settings |
| `crates/browser/ui` | Its own pages' markup and CSS; `words/` their Uzbek and Russian |
| `crates/linux` | The window on Linux: GTK 4, WebKitGTK |
| `crates/desk` | What shows a Bek app in a GTK window, the web apart: for `crates/linux`'s tabs and for windows of one app |
| `crates/android` | The window on Android: GameActivity, the phone's keyboard, WebView |
| `android` | The Android app's Gradle project and its Java side |
| `crates/bek-browser` | The program |
| `crates/bek-store` | Bek Store: the store in a window of its own, with no web engine |
| `xtask` | `check`, `run`, `shot`, `try`, `deb`, `flatpak`, `apk` |
| `packaging` | The desktop entry, the icon, the metainfo; `flatpak/` the Flatpak's manifest |
| `tests/pages` | Local pages the shots open |
| `tests/apps` | Bek apps the tests open |

Code style: [`docs/code-style.md`](docs/code-style.md).

## License

MIT — see [LICENSE](LICENSE).
