//! What the platform's window tells a window (events, and what pages say),
//! and what it is told to do back (effects).

use std::path::PathBuf;

use render::Rect;

use apphost::{AudioAsk, AudioView, PickAsk, Picked, VideoAsk};

use crate::apps::AppInput;
use crate::downloads;
use crate::input::{Cursor, Key, Modifiers, Pointer};
use crate::prompts::Permission;
use crate::tabs::{Picture, TabId};
use crate::window_buttons::{WindowButton, WindowButtons};

/// What happened, as the platform's window tells it.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The mouse over the bar, at a place on it.
    Pointer { action: Pointer, at: (f32, f32), modifiers: Modifiers },
    /// The mouse over the open popup, at a place on it.
    PopupPointer { action: Pointer, at: (f32, f32) },
    /// The popup closed itself: a click outside it, or Escape.
    PopupClosed,
    /// A key pressed wherever the keyboard is: the browser takes its
    /// shortcuts, before the page or the field sees them.
    Shortcut { key: Key, modifiers: Modifiers },
    /// A key pressed in the bar, which the input method did not take.
    Key { key: Key, modifiers: Modifiers },
    /// A phone's Back button: what is open closed, else the page in front
    /// sent back. Not taken when there is nowhere to go back to: the phone
    /// then leaves the browser.
    Back,
    /// Text typed, as the input method gives it.
    Text(String),
    /// What the input method is composing, not yet typed; empty once done.
    Preedit(String),
    /// The clipboard's text, asked for by [`Effect::Paste`].
    Pasted(String),
    /// The keyboard went from the bar to the page.
    Blurred,
    /// A tab's page said something about itself.
    Page { tab: TabId, news: News },
    /// What became of a download.
    Download { id: u64, news: downloads::News },
    /// Woken: an app's component has come, an app's fetch has its answer,
    /// or the frame an app asked for is due.
    Tick,
    /// What a person did to the app in a tab.
    App { tab: TabId, input: AppInput },
    /// What became of the file picker the app in a tab asked for
    /// ([`Effect::Pick`]).
    Picked { tab: TabId, id: u32, picked: Picked },
    /// What plays now, for the apps to follow ([`Effect::Audio`]).
    Audio(AudioView),
    /// A frame of the video the app in a tab plays ([`Effect::Video`]),
    /// `width` by `height`, straight RGBA.
    VideoFrame { tab: TabId, width: u32, height: u32, rgba: Vec<u8> },
    /// The video the app in a tab played ended, or could not play.
    VideoEnded(TabId),
    /// How much larger than their CSS says the desktop draws text: its
    /// text scaling, 1 by default.
    TextScale(f32),
    /// The window was maximized, or no longer is.
    Maximized(bool),
    /// The desktop's layout of the window's buttons.
    WindowButtons(WindowButtons),
    /// Addresses another program asked the browser to open (a link
    /// clicked in it): a tab each, after the others, the first in front.
    Open(Vec<String>),
    /// Whether the browser is the desktop's default; `None` when the
    /// desktop's settings say, not the browser (it is not installed, or
    /// runs in a sandbox).
    DefaultBrowser(Option<bool>),
}

/// What a page says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Title(String),
    Address(String),
    Loading(bool),
    /// How far it has loaded, in percent.
    Progress(u8),
    History {
        back: bool,
        forward: bool,
    },
    /// Its site's icon; `None` once it has none.
    Icon(Option<Picture>),
    /// How large it is drawn now, in percent.
    Zoom(u16),
    /// Whether the certificate of the page it now shows is trusted.
    Trusted(bool),
    /// The Bek app it says is its own (`<link rel="bek-app" href>`), to
    /// be offered in the address field; `None` for none.
    AppLink(Option<String>),
    /// How many matches finding in it found.
    Found(u32),
    /// Its address could not be opened: the browser's page saying why
    /// shows in its place.
    Failed,
    /// It asks to use something: question `id`, answered by
    /// [`Effect::Answer`].
    Asks {
        id: u64,
        permission: Permission,
    },
    /// Its site's certificate is not trusted: question `id`, to open it
    /// anyway.
    Untrusted {
        id: u64,
        uri: String,
    },
    /// It opened a page of its own in a new window (`window.open`, a
    /// link's `target`), which the platform's window has already made: the
    /// page becomes a tab after it ([`Effect::Adopt`]).
    Created,
    /// A link to open in a tab behind it (a middle or Ctrl click).
    OpenBehind(String),
    /// A Bek app it led to — a link to a component clicked, or a server
    /// answering with one — which the platform's window did not load: the
    /// app opened in the tab itself when the page had shown nothing yet
    /// (`here`), else in a tab after it, the page kept.
    App {
        uri: String,
        here: bool,
    },
    /// It asks to be closed (`window.close()`).
    CloseRequested,
}

/// Which way a page goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Forward,
    Reload,
    Stop,
}

/// What the platform's window must do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// A page made for a new tab, loading `uri`.
    Open {
        tab: TabId,
        uri: String,
    },
    /// A surface made for a tab that shows an app, which the window draws
    /// ([`super::Window::draw_app`]).
    OpenApp(TabId),
    /// The page the platform made for [`News::Created`] is this tab's.
    Adopt(TabId),
    Load {
        tab: TabId,
        uri: String,
    },
    /// The tab's page put in front of the others.
    Show(TabId),
    /// The tab's page closed for good.
    Close(TabId),
    Go {
        tab: TabId,
        way: Way,
    },
    /// The tab's page drawn this large, in percent.
    Zoom {
        tab: TabId,
        percent: u16,
    },
    /// `text` looked for in the tab's page, its first match shown.
    Find {
        tab: TabId,
        text: String,
    },
    FindNext(TabId),
    FindPrevious(TabId),
    /// Finding in the tab's page given up, its matches no longer marked.
    FindDone(TabId),
    Print(TabId),
    /// The tab's page's developer tools opened.
    Inspect(TabId),
    /// The keyboard given to the bar: what is typed goes to its field.
    FocusBar,
    /// The keyboard given to the tab's page.
    FocusPage(TabId),
    /// Text put on the clipboard.
    Copy(String),
    /// A secret an app copied (a password) put on the clipboard, and
    /// taken off again after half a minute unless something else was
    /// copied since.
    CopySecret(String),
    /// The clipboard's text asked for; it comes back as [`Event::Pasted`].
    Paste,
    /// A site's question answered.
    Answer {
        id: u64,
        allow: bool,
    },
    /// A popup opened below `anchor` (a place on the bar), `size` large;
    /// as its page grows, [`super::Window::popup_size`] says how large.
    /// One that takes the keyboard (`grabs`, a menu) closes at a click
    /// outside it; one that does not (the address field's suggestions)
    /// leaves the keyboard where it is.
    OpenPopup {
        anchor: Rect,
        size: (f32, f32),
        grabs: bool,
    },
    ClosePopup,
    /// A downloaded file opened with what the desktop opens it with.
    OpenFile(PathBuf),
    /// A downloaded file shown in its folder.
    ShowFile(PathBuf),
    /// Another browser window opened; a private one keeps nothing it
    /// visits, its cookies and its cache gone with it.
    NewWindow {
        private: bool,
    },
    /// What every window shares changed — the sites visited or kept, the
    /// store, the settings: each window woken ([`Event::Tick`]) to show
    /// it, and to look and block by [`Window::settings`](super::Window::settings).
    Shared,
    /// The browser made the desktop's default, for the web's addresses
    /// and pages; [`Event::DefaultBrowser`] says whether it is now.
    MakeDefault,
    /// Every site's cookies, storage and cache cleared.
    ClearSiteData,
    /// What a window button does: minimize, maximize or restore, close.
    Window(WindowButton),
    /// The app `target` names (an installed app's name, or an app's
    /// address) opened in a window of its own: `bek-browser --app`.
    LaunchApp(String),
    /// The app put on a phone's home screen: an icon there, its letter on
    /// its colour, that opens it in a window of its own.
    AddToHome(crate::desktop::Launcher),
    /// The desktop's file dialog shown for the app in a tab (`pick`): a
    /// file to open, read; or where to save what it hands, written. What
    /// became of it comes back as [`Event::Picked`].
    Pick {
        tab: TabId,
        ask: PickAsk,
    },
    /// What the app in a tab asked of the sound, which plays one song at
    /// a time for all of them (its path is in the shared files:
    /// [`crate::apps::shared_file`]); what plays comes back as
    /// [`Event::Audio`].
    Audio {
        tab: TabId,
        ask: AudioAsk,
    },
    /// What the app in a tab asked of its video: its frames come back as
    /// [`Event::VideoFrame`], its end as [`Event::VideoEnded`].
    Video {
        tab: TabId,
        ask: VideoAsk,
    },
    /// The mouse pointer's look over the bar.
    Cursor(Cursor),
}

/// What an event came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub effects: Vec<Effect>,
    /// Whether the browser took the event: a key it did not take goes on
    /// to the page; a press it did not take, on the strip, drags the window.
    pub handled: bool,
}

impl Outcome {
    /// Taken, with these effects.
    #[must_use]
    pub fn taken(effects: Vec<Effect>) -> Self {
        Self { effects, handled: true }
    }
}
