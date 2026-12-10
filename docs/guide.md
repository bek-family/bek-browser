# bek-browser: a guide

bek-browser opens two kinds of pages: the web, through WebKitGTK, and
**Bek apps** — WebAssembly components drawn by the browser's own engine,
each allowed only what it declares and you grant. This guide is for people
who use it; building it is in the [README](../README.md).

## Installing

bek-browser runs on Linux with GTK 4.20 or newer and WebKitGTK 6.0 2.50 or
newer: Ubuntu 26.04, Debian 14, Fedora 43, or any distribution through
Flatpak.

- **Debian, Ubuntu:** `sudo apt install ./bek-browser_0.1.0_amd64.deb`
  installs the browser, its icon and its menu entry, and the libraries it
  needs. `sudo apt remove bek-browser` removes it; what it kept of yours
  stays in your home folder (below).
- **Flatpak:** `flatpak install --user bek-browser.flatpak` installs it on
  GNOME's runtime (Flathub provides the runtime when it is missing). It
  runs in Flatpak's sandbox: it may reach the network and your Downloads
  folder, and nothing else of yours.

Start it from your desktop's menu, or with `bek-browser`, followed by
addresses to open: `bek-browser example.com notes.html "rust books"` opens a
tab for each — a site, a file, or words to search for. `--private` opens a
private window.

**Android:** bek-browser runs on Android 9 and newer as an app among the
phone's others (`cargo xtask apk --install` puts it on a phone; see the
README). It is the same browser in a phone's shape: one window, its tabs
on the strip, the menu with what a phone does (a new tab, zoom, the
settings). A finger taps, drags a page — let go moving, it moves on and
slows — and double-taps a word; held still on a text field, it opens the
field's menu (Cut, Copy, Paste, Select all). The phone's own keyboard
types into the bar and into apps, with the keys for
each field (a number's, a phone number's, a password's, which the keyboard
does not learn). Back puts the keyboard away, then gives up what was
typed in the bar, then goes back in the app and the tab; from a tab with
nowhere to go back to it goes to the start page, and from there the
browser goes behind your other apps. Web pages open in their tabs, in
Android's WebView (keep "Android System WebView" up to date: an old one
breaks some sites); a file a page downloads goes to Downloads, the
system telling of it in a notification. An app goes on the phone's home
screen from the menu ("Add to home screen") or its page on the start
page: its icon, its letter on its colour, opens it alone, as an app of
the phone's, with nothing of the browser's; Back leaves it for the home
screen, and the browser's own icon brings the browser back as it was. Apps' songs play through the phone's player; "Add
songs", "Add files" and "Save a copy" open the phone's own file picker.
The phone's camera, calls and messages are not yet reached, as on the
desktop, nor are videos played.

Only one bek-browser runs at a time: starting it again (a link clicked in
another program, `bek-browser address` in a terminal) opens the address in a
new tab of the window you used last, and starting it with no address opens
a new window.

## The window

The bar at the top is the window's title bar too: drag it to move the
window, double-click it to maximize. On it are the tabs, then Back, Forward
and Reload, the address field, and the menu (⋮).

- **The address field** takes an address (`example.com` opens over HTTPS,
  `localhost:8000` over HTTP), a file's path, or words to search for with
  the search engine you chose. As you type it suggests what you mean:
  Enter's own choice first, then your bookmarks, then the sites you visited;
  ↑ and ↓ choose one.
- **The star** at the right of the field keeps the page as a bookmark, or
  lets it go (Ctrl+D). Bookmarks show on the start page and in the
  suggestions.
- **A padlock** before the address says the connection is encrypted and
  its certificate trusted; a warning sign says it is not. A site whose
  certificate is not trusted is not opened until you say so.
- **A site's questions** — to use the camera, to know where you are — wait
  in a row below the toolbar until you answer.
- **A new tab** opens on the start page: your apps, your bookmarks, the
  sites you visited last, and the store.

### Keys

| Keys | What |
|---|---|
| Ctrl+T, Ctrl+W | A new tab; the tab closed |
| Ctrl+N, Ctrl+Shift+N | A new window; a new private window |
| Ctrl+Tab, Ctrl+Shift+Tab | The next tab; the one before (Ctrl+PageDown, Ctrl+PageUp too) |
| Ctrl+1 … Ctrl+8, Ctrl+9 | The tab at that place; the last tab |
| Ctrl+L, Alt+D, F6 | The address field |
| Alt+←, Alt+→ | Back, Forward |
| Ctrl+R, F5 | Reload |
| Ctrl+F; F3, Shift+F3 | Find in the page; the next match, the one before |
| Ctrl+= , Ctrl+-, Ctrl+0 | Larger, smaller, as it was |
| Ctrl+D | Bookmark the page |
| Ctrl+P | Print |
| Ctrl+J | Downloads |
| F12, Ctrl+Shift+I | Developer tools |

## Bek apps and the store

A Bek app opens like a site — from its address typed or pasted (a `.wasm`
file on a site or on your computer), a link to it clicked on a page, or the
start page — and runs in its tab, in a column as wide as a phone's page. A
link to an app opens it in a tab of its own, after the page, rather than
downloading it; so does any address whose server answers with a
WebAssembly app (`application/wasm`). An address that ends in `.wasm` but
is a site's page about the file (GitHub shows one) shows that page, and its
**Raw** or download link opens the app. A site may name its own app: the
address field then offers **Open as app**.

### Your files

An app reaches your files in two ways. One whose page in the store asks
to *read and write your files* finds a shared folder of its own, as a
phone's apps do: `~/.local/share/bek-browser/shared/`, with Pictures,
Music, Movies, Documents and Download in it — not your home folders.
And any app may ask you for a file: its **Open** or **Save** shows your
desktop's own file dialog, and the app gets the file you pick there, and
that one alone — read whole, at most 64 MiB — or saves what it holds
where you pick. An app that has the shared folder can have the files you
pick, as many as you like, copied into it: Music's **Add songs**, Files'
**Add files** in a folder (and **Save a copy** on a file). Nothing else of
your computer reaches it.

Apps play songs and videos as a phone does: one song at a time for all of
them (Music, a song opened in Files), on while its tab is behind, stopped
when its tab closes or goes elsewhere; a video in the app's page (Photos),
with its sound. They play through GStreamer, as WebKitGTK plays the web's:
the `.deb` brings its plugins (MP3, MP4 and the common codecs), a Flatpak
has them in its runtime.

An app may put text on the clipboard when you tap its **Copy**, and at no
other time. A password it copies (Vault's) leaves the clipboard again after
30 seconds, unless something else was copied since. An app's slider
follows the mouse as you drag it, or moves to where you click.

An app's text fields work as a desktop's do. The field you type in is
ringed in blue and shows a blinking caret. A click puts the caret, a drag
selects, and a double click selects a word (a triple, all of it). The
arrows, Home and End move the caret, a word at a time with Ctrl, and
Shift selects as it moves. Backspace and Delete take a letter, or a word
with Ctrl. **Ctrl+C**, **Ctrl+X**, **Ctrl+V** and **Ctrl+A** copy, cut,
paste and select all, whatever the keyboard's layout, and the right
button opens a menu of the four. A password's characters are never
copied or cut. A line too long for its field scrolls to keep the caret in
sight. In a text area, Enter starts a new line and the arrows go up and
down its lines.

Back (←, Alt+Left) goes back within an app first — out of a folder, a
player, a dialog — and then to the page the tab showed before it: the
start page, or a site; Forward comes to it again.

### Apps on the desktop

Any app open in a tab can be put among your desktop's apps, as other
browsers install a web app: the menu's **Add to desktop** gives it an entry
of its own in the desktop's list of apps, with its icon, and opens it in a
window of its own, apart from the browser, in place of its tab. An app
installed from the store has **Add to desktop** on its page too. The window
has the app's title and a Back button; Alt+Left goes back, Ctrl+R starts
the app again, Ctrl+plus and Ctrl+minus zoom, Ctrl+W closes it. Opened
again while it is open, it comes to the front. The app keeps what it saves
in the same place in its window as in a tab. **Remove from desktop** (in
the menu, on the app's tab, or on its page) takes the entry off; removing
the app takes it off too. An installed app's entry opens it by its name, so
it opens the version the store last updated; an app from another site's
address is fetched from there each time it opens. A private window's apps
are not put on the desktop.

The window is `bek-browser --app <name or address>`, which you can run
yourself: `bek-browser --app notes`, `bek-browser --app ./my-app.wasm`.

The store lists the apps bek-family publishes
([bek-family/store](https://github.com/bek-family/store)): the phone's
Calculator, Calendar, Clock, Contacts, Files, Music, Notes, Photos, Todo
and the rest (Phone, Messages and Camera find no calls, messages or camera
on a computer). Another repository is named in
`~/.config/bek-browser/repository`:

```
url: https://example.com/repository
key: <the repository's public key, in hexadecimal>
```

An app is installed only when it is what the repository's signed index
says it is, signed by its publisher. Its page on the start page says what
it may do — keep data, reach the sites it names, read and write your
files, show notifications, use the camera — each a switch you can turn
off; then it runs without it. **Remove** (pressed twice) removes the app
and what it kept.

## Settings

The menu's **Settings** opens them in a tab:

- **Search with:** DuckDuckGo, Google, Bing or Yandex.
- **Look:** as the desktop, light, or dark.
- **Language:** the browser's own pages and its words in English, Uzbek or
  Russian (as the desktop, by default); sites are asked for their pages in
  it too.
- **When it starts:** the tabs left open last time, in every window, or
  the start page.
- **Privacy:** trackers and ads blocked (by default), history cleared,
  cookies and sites' data cleared.
- **About:** the version, whether a newer one is out, and whether
  bek-browser is your default browser — **Make it the default** makes it
  open the web's links from every program. (A Flatpak's default is chosen
  in your desktop's settings.)

### Updates

Once a day bek-browser asks GitHub whether a newer release is out; the
About row and the menu then offer it, and **Download** opens its page.
**Check for updates** asks now. The request carries nothing of yours. A
Flatpak is kept up to date by Flatpak instead.

## Private windows

A private window (Ctrl+Shift+N, or the menu) has a purple strip. What you
do in it is forgotten when it closes: the sites you visit are not kept in
the history, its tabs are not reopened, and its pages' cookies, storage and
cache — and what the Bek apps opened in it keep — live in memory, or in a
folder removed with it. Your bookmarks and downloads are kept as in any
window.

## What it keeps, and where

| Where | What |
|---|---|
| `~/.local/share/bek-browser/` | History (`history.json`), bookmarks (`bookmarks.json`), the tabs left open (`session.json`), cookies (`cookies.sqlite`) and sites' storage; the apps installed (`installed.json`, `packages/`) and what they keep (`apps/`) |
| `~/.config/bek-browser/` | The settings (`settings.json`), the store's repository (`repository`) |
| `~/.cache/bek-browser/` | Compiled apps, the blocking rules, when updates were last asked for |
| `~/.local/share/applications/` | The entries of the apps put on the desktop (`io.github.bek_family.Browser.app_*.desktop`); their icons are in `~/.local/share/bek-browser/icons/` |

A Flatpak keeps them in `~/.var/app/io.github.bek_family.Browser/`
instead. Removing a folder is forgetting what it holds.
