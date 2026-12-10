//! The start page a new tab opens on (`bek://start`): the apps installed,
//! as tiles that open them; what the store offers, a row each with what
//! can be done (install, open, update); and, for an app installed, its own
//! page — what it may do, each a switch, the way to put it among the
//! desktop's apps, and the way to remove it. A page of Bek's engine
//! (`ui/start.html`), drawn by the browser.

use std::time::Instant;

use page::dom::NodeId;
use render::{Canvas, Fonts};

use crate::bookmarks::Bookmarks;
use crate::desktop::Desktop;
use crate::history::{History, bare};
use crate::input::Cursor;
use crate::language::Language;
use crate::store::{Installed, Job, Offer, Store};
use crate::view::{Error, View};

const MARKUP: &str = include_str!("../ui/start.html");
const STYLE: &str = include_str!("../ui/start.css");
const TILE: &str = include_str!("../ui/tile.html");
const LISTING: &str = include_str!("../ui/listing.html");
const NEED: &str = include_str!("../ui/need.html");
const SITE: &str = include_str!("../ui/site.html");
/// How many recent sites the page shows.
const RECENT: usize = 6;

/// The colours an app's letter sits on, as Bek UI's tiles have them; an
/// app's name picks one.
const TINTS: [&str; 8] =
    ["#2f80ed", "#2db55d", "#8e5cf7", "#ff8a00", "#00a6a6", "#e8457c", "#4c6ef5", "#34a853"];

/// What a click on the start page does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The app opened in this tab.
    Open(String),
    Install(String),
    /// The app's own page shown.
    Details(String),
    /// Back to the apps and the store.
    Home,
    /// A site kept or visited, opened in this tab.
    Visit(String),
    /// The app let do a need, or no longer.
    Allow {
        app: String,
        need: String,
        on: bool,
    },
    /// The app removed, with what it kept (asked twice).
    Remove(String),
    /// The app put among the desktop's apps, or taken off them.
    Desktop(String),
}

/// The page, and whose own page it shows, if any.
pub struct StartPage {
    view: View,
    details: Option<String>,
    /// Whether Remove has been pressed once, to be pressed again.
    removing: bool,
    /// Whether it is a phone's: an app goes on its home screen.
    phone: bool,
}

impl StartPage {
    /// The page as its files describe it.
    ///
    /// # Errors
    ///
    /// When its markup or stylesheet is wrong: a fault of the build.
    pub fn new(language: Language) -> Result<Self, Error> {
        let view = View::new(MARKUP, STYLE, language)?;
        Ok(Self { view, details: None, removing: false, phone: false })
    }

    /// The page made a phone's: its apps go on the home screen, not the
    /// desktop.
    pub fn set_phone(&mut self) {
        self.phone = true;
    }

    /// Whether it says it is a private window's.
    ///
    /// # Errors
    ///
    /// Never in practice: an attribute's change.
    pub fn set_private(&mut self, private: bool) -> Result<(), Error> {
        let note = self.view.find("private-note")?;
        Ok(self.view.show(note, private)?)
    }

    /// The page in `language`, scrolled as it was, showing what it showed.
    ///
    /// # Errors
    ///
    /// As [`StartPage::new`].
    pub fn translate(&mut self, language: Language) -> Result<(), Error> {
        self.view = self.view.translated(MARKUP, STYLE, language)?;
        Ok(())
    }

    /// The page made to show `store` as it is now, and which apps are on
    /// the `desktop`.
    ///
    /// # Errors
    ///
    /// When a word is too long for a document to hold.
    pub fn show(
        &mut self,
        store: &Store,
        sites: (&History, &Bookmarks),
        desktop: &Desktop,
    ) -> Result<(), Error> {
        let details = self.details.clone().and_then(|name| store.find(&name).cloned());
        if details.is_none() {
            self.details = None;
        }
        let (home, page) = (self.view.find("home")?, self.view.find("details")?);
        self.view.show(home, details.is_none())?;
        self.view.show(page, details.is_some())?;
        self.show_installed(store)?;
        self.show_offer(store)?;
        let (history, bookmarks) = sites;
        let kept: Vec<(&str, &str)> =
            bookmarks.all().iter().map(|b| (b.uri.as_str(), b.label())).collect();
        self.show_sites(("kept", "kept-section"), &kept)?;
        let recent: Vec<(&str, &str)> =
            history.recent(RECENT).into_iter().map(|v| (v.uri.as_str(), v.label())).collect();
        self.show_sites(("recent", "recent-section"), &recent)?;
        if let Some(app) = details {
            let on_desktop = desktop.has(&app.name);
            self.show_details(&app, on_desktop)?;
        }
        Ok(())
    }

    /// The app `name`'s own page shown, or the apps again for `None`.
    pub fn open_details(&mut self, name: Option<String>) {
        self.details = name;
        self.removing = false;
    }

    /// Remove pressed: whether it was pressed before, the app then to go.
    pub fn press_remove(&mut self) -> bool {
        std::mem::replace(&mut self.removing, true)
    }

    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool, scale: f32) {
        self.view.draw(canvas, fonts, dark, scale);
    }

    /// What a click at a place does.
    pub fn action_at(&mut self, fonts: &mut Fonts, at: (f32, f32)) -> Option<Action> {
        let (node, control) = self.view.control_at(fonts, at)?;
        let app = || self.app_of(node);
        Some(match control.as_str() {
            "open-app" => Action::Open(app()?),
            "install" => Action::Install(app()?),
            "details" => Action::Details(app()?),
            "home" => Action::Home,
            "visit" => Action::Visit(self.view.document.get_attribute(node, "data-uri")?),
            "remove" => Action::Remove(app()?),
            "desktop" => Action::Desktop(app()?),
            "need" => {
                let need = self.view.document.get_attribute(node, "data-need")?;
                let on = self.view.document.get_attribute(node, "data-on").is_none();
                Action::Allow { app: app()?, need, on }
            }
            _ => return None,
        })
    }

    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        self.view.hover(fonts, at)
    }

    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        self.view.press(fonts, at);
    }

    /// The press held moved to `at` at `now`: the page scrolled once it is
    /// a drag. `None` with nothing held; else whether the page moved.
    pub fn drag(&mut self, at: (f32, f32), now: Instant) -> Option<bool> {
        self.view.drag(at, now)
    }

    /// The press let go at `now`: whether it was a drag, which clicks
    /// nothing and may leave the page moving on.
    pub fn release(&mut self, now: Instant) -> bool {
        self.view.release(now)
    }

    /// The page a drag left moving moved on to `now`: whether it moved.
    pub fn fling(&mut self, now: Instant) -> bool {
        self.view.fling(now)
    }

    /// When the page a drag left moving next moves, while it does.
    #[must_use]
    pub fn next_frame(&self) -> Option<Instant> {
        self.view.next_frame()
    }

    /// The page scrolled by `by` at a place: whether it moved.
    pub fn scroll(&mut self, at: (f32, f32), by: (f32, f32)) -> bool {
        self.view.scroll_at(at, by)
    }

    /// The page's text: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.view.document.outline()
    }

    /// Sites in the list `holder` (its section hidden for none): each its
    /// host's letter, its title, its host.
    fn show_sites(
        &mut self,
        (holder, section): (&str, &str),
        sites: &[(&str, &str)],
    ) -> Result<(), Error> {
        let (holder, section) = (self.view.find(holder)?, self.view.find(section)?);
        self.clear(holder);
        for (uri, title) in sites {
            let host = bare(uri).split(['/', '?', '#']).next().unwrap_or_default().to_owned();
            let row = self.element("listing", SITE, &host)?;
            self.view.document.toggle_class(row, "site", true)?;
            self.view.document.set_attribute(row, "data-control", "visit")?;
            self.view.document.set_attribute(row, "data-uri", uri)?;
            self.fill(row, &host, title, Some(&host))?;
            let letter = self.view.find_in(row, ".letter")?;
            let first =
                host.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            self.view.write(letter, &first)?;
            self.view.document.append_child(holder, row)?;
        }
        self.view.show(section, !sites.is_empty())?;
        Ok(())
    }

    fn show_installed(&mut self, store: &Store) -> Result<(), Error> {
        let (holder, empty) = (self.view.find("installed")?, self.view.find("installed-empty")?);
        self.clear(holder);
        for app in store.installed() {
            let tile = self.element("tile", TILE, &app.name)?;
            self.view.document.set_attribute(tile, "data-control", "open-app")?;
            self.fill(tile, &app.name, &app.title, None)?;
            self.view.document.append_child(holder, tile)?;
        }
        self.view.show(empty, store.installed().is_empty())?;
        Ok(())
    }

    fn show_offer(&mut self, store: &Store) -> Result<(), Error> {
        let (holder, status) = (self.view.find("listings")?, self.view.find("store-status")?);
        self.clear(holder);
        let words = match store.offer() {
            Offer::NotSetUp => self.view.words("word-not-set-up")?,
            Offer::Loading => self.view.words("word-loading")?,
            Offer::Failed(why) => self.view.words("word-failed")?.replace("{why}", why),
            Offer::Ready(index) if index.apps.is_empty() => self.view.words("word-empty-store")?,
            Offer::Ready(index) => {
                for entry in &index.apps {
                    let listing = self.listing(store, &entry.app())?;
                    self.view.document.append_child(holder, listing)?;
                }
                String::new()
            }
        };
        self.view.write(status, &words)?;
        self.view.show(status, !words.is_empty())?;
        self.view.show(holder, words.is_empty())?;
        Ok(())
    }

    /// A store's row for `app`, with what can be done to it now.
    fn listing(&mut self, store: &Store, app: &package::Manifest) -> Result<NodeId, Error> {
        let (_, language) = crate::apps::locale();
        let listing = self.element("listing", LISTING, &app.name)?;
        self.fill(listing, &app.name, app.title(&language), Some(app.about(&language)))?;
        let installed = store.find(&app.name);
        let (words, control, busy) = match (store.job(&app.name), installed) {
            (Some(Job::Installing(_)), _) => ("word-installing", "", true),
            (Some(Job::Failed(_)), _) => ("word-retry", "install", false),
            (None, Some(kept)) if package::newer(&app.version, &kept.version) => {
                ("word-update", "install", false)
            }
            (None, Some(_)) => ("word-open", "open-app", false),
            (None, None) => ("word-install", "install", false),
        };
        let action = self.view.find_in(listing, ".action")?;
        let word = self.view.words(words)?;
        self.view.write(action, &word)?;
        self.view.document.set_attribute(action, "data-control", control)?;
        self.view.document.toggle_class(action, "busy", busy)?;
        self.view.document.toggle_class(action, "primary", control == "install")?;
        Ok(listing)
    }

    fn show_details(&mut self, app: &Installed, on_desktop: bool) -> Result<(), Error> {
        let page = self.view.find("details")?;
        self.view.document.set_attribute(page, "data-app", &app.name)?;
        let meta = self.view.words("word-meta")?.replace("{version}", &app.version);
        let meta = meta.replace("{publisher}", short(&app.publisher));
        for (id, text) in [
            ("details-title", app.title.as_str()),
            ("details-about", &app.about),
            ("details-meta", &meta),
        ] {
            let node = self.view.find(id)?;
            self.view.write(node, text)?;
        }
        let (open, remove) = (self.view.find("details-open")?, self.view.find("details-remove")?);
        let open_words = self.view.words("word-open")?;
        self.view.write(open, &open_words)?;
        let desktop = self.view.find("details-desktop")?;
        let words = match (self.phone, on_desktop) {
            (true, _) => "word-on-home",
            (false, true) => "word-off-desktop",
            (false, false) => "word-on-desktop",
        };
        let desktop_words = self.view.words(words)?;
        self.view.write(desktop, &desktop_words)?;
        let sure = if self.removing { "word-remove-sure" } else { "word-remove" };
        let remove_words = self.view.words(sure)?;
        self.view.write(remove, &remove_words)?;
        self.show_needs(app)
    }

    fn show_needs(&mut self, app: &Installed) -> Result<(), Error> {
        let (holder, empty) = (self.view.find("needs")?, self.view.find("needs-empty")?);
        self.clear(holder);
        for need in &app.needs {
            let row = self.element("need", NEED, &app.name)?;
            self.view.document.set_attribute(row, "data-control", "need")?;
            self.view.document.set_attribute(row, "data-need", need)?;
            let on = app.allowed.contains(need);
            let switch = self.view.find_in(row, "input")?;
            if on {
                self.view.document.set_attribute(row, "data-on", "")?;
                self.view.document.set_attribute(switch, "checked", "")?;
            }
            let label = self.view.find_in(row, ".label")?;
            let words = self
                .view
                .words(&format!("need-{need}"))
                .or_else(|_| self.view.words("need-other"))?;
            self.view.write(label, &words.replace("{need}", need))?;
            self.view.document.append_child(holder, row)?;
        }
        self.view.show(empty, app.needs.is_empty())?;
        Ok(())
    }

    /// An element of `class` for the app `name`, holding `markup`.
    fn element(&mut self, class: &str, markup: &str, name: &str) -> Result<NodeId, Error> {
        let document = &mut self.view.document;
        let node = document.create_element("div")?;
        document.toggle_class(node, class, true)?;
        document.set_attribute(node, "data-app", name)?;
        self.view.set_markup(node, markup)?;
        Ok(node)
    }

    /// An app's letter on its colour, its title, and what it is about.
    fn fill(
        &mut self,
        node: NodeId,
        name: &str,
        title: &str,
        about: Option<&str>,
    ) -> Result<(), Error> {
        let letter =
            title.chars().next().map(|first| first.to_uppercase().to_string()).unwrap_or_default();
        let (icon, glyph) =
            (self.view.find_in(node, ".icon")?, self.view.find_in(node, ".letter")?);
        self.view.document.set_style(icon, "background", tint(name))?;
        self.view.write(glyph, &letter)?;
        let shown = self.view.find_in(node, ".name")?;
        self.view.write(shown, title)?;
        if let Some(about) = about {
            let line = self.view.find_in(node, ".about")?;
            self.view.write(line, about)?;
        }
        Ok(())
    }

    /// `holder`'s children let go.
    fn clear(&mut self, holder: NodeId) {
        for child in self.view.document.children(holder) {
            self.view.document.release(child);
        }
    }

    /// The app the element `node` is of: its own `data-app`, or the
    /// nearest around it.
    fn app_of(&self, node: NodeId) -> Option<String> {
        let mut around = Some(node);
        while let Some(id) = around {
            if let Some(app) = self.view.document.get_attribute(id, "data-app") {
                return Some(app);
            }
            around = self.view.document.parent(id);
        }
        None
    }
}

/// The colour an app's name picks.
pub(crate) fn tint(name: &str) -> &'static str {
    let picked =
        name.bytes().fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(usize::from(byte)));
    TINTS[picked % TINTS.len()]
}

/// A publisher as people read it: its key's first characters.
fn short(publisher: &str) -> &str {
    publisher.get(..12).unwrap_or(publisher)
}
