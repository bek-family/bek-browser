//! A popup of the browser's own, hanging below the button that opened it:
//! the menu (`ui/menu.html`), or the list of downloads (`ui/downloads.html`,
//! a row each from `ui/download.html`). Pages of Bek's engine like the bar,
//! drawn on a surface of their own, above the page.

use page::dom::NodeId;
use render::{Canvas, Fonts};

use crate::downloads::{Download, State};
use crate::input::Cursor;
use crate::keys::Command;
use crate::language::Language;
use crate::suggest::{Source, Suggestion};
use crate::view::{Error, View};

const MENU: &str = include_str!("../ui/menu.html");
const DOWNLOADS: &str = include_str!("../ui/downloads.html");
const DOWNLOAD: &str = include_str!("../ui/download.html");
const SUGGESTIONS: &str = include_str!("../ui/suggestions.html");
const SUGGESTION: &str = include_str!("../ui/suggestion.html");
const STYLE: &str = include_str!("../ui/popup.css");

/// How wide a popup is: `ui/popup.css`'s `.popup`.
pub const WIDTH: f32 = 300.0;
/// How tall a popup may be, at most.
const MOST_HEIGHT: u32 = 640;
/// How many downloads the list shows: the newest.
const SHOWN_DOWNLOADS: usize = 8;

/// Which popup it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Menu,
    Downloads,
    /// What the address field could go to, below it.
    Suggestions,
}

/// What a place on a popup does when clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Command(Command),
    /// A download's file opened.
    Open(u64),
    /// A download's file shown in its folder.
    Show(u64),
    /// The address field's suggestion at this place, gone to.
    Suggestion(usize),
}

/// A popup's page.
pub struct Popup {
    pub kind: Kind,
    view: View,
    /// The menu's zoom; the list's rows and the words for nothing in it.
    zoom: Option<NodeId>,
    list: Option<(NodeId, NodeId)>,
    rows: Vec<(u64, NodeId)>,
    /// How wide it is: a menu's width, or the address field's.
    width: f32,
}

impl Popup {
    /// The popup `kind`, as its files describe it.
    ///
    /// # Errors
    ///
    /// When its markup or stylesheet is wrong: a fault of the build.
    pub fn new(kind: Kind, language: Language) -> Result<Self, Error> {
        let markup = match kind {
            Kind::Menu => MENU,
            Kind::Downloads => DOWNLOADS,
            Kind::Suggestions => SUGGESTIONS,
        };
        let view = View::new(markup, STYLE, language)?;
        let (zoom, list) = match kind {
            Kind::Menu => (Some(view.find("zoom-level")?), None),
            Kind::Downloads => (None, Some((view.find("list")?, view.find("empty")?))),
            Kind::Suggestions => (None, Some((view.find("list")?, view.find("suggestions")?))),
        };
        Ok(Self { kind, view, zoom, list, rows: Vec::new(), width: WIDTH })
    }

    /// The menu's zoom shown at `percent`.
    ///
    /// # Errors
    ///
    /// Never in practice: a word's change.
    pub fn show_zoom(&mut self, percent: u16) -> Result<(), Error> {
        if let Some(zoom) = self.zoom {
            self.view.write(zoom, &format!("{percent}%"))?;
        }
        Ok(())
    }

    /// The menu's item for a newer release shown, saying its `version`;
    /// hidden for none.
    ///
    /// # Errors
    ///
    /// Never in practice: an attribute's change.
    pub fn show_update(&mut self, version: Option<&str>) -> Result<(), Error> {
        if self.kind != Kind::Menu {
            return Ok(());
        }
        let (item, label) = (self.view.find("update")?, self.view.find("update-label")?);
        if let Some(version) = version {
            let words = self.view.words("word-update-to")?.replace("{version}", version);
            self.view.write(label, &words)?;
        }
        Ok(self.view.show(item, version.is_some())?)
    }

    /// The menu's item that puts the app in front among the desktop's
    /// apps, or takes it off them (`Some(true)`, once it is there) — on a
    /// phone (`phone`), on its home screen; hidden for `None`, when the tab
    /// shows no app.
    ///
    /// # Errors
    ///
    /// Never in practice: a word's change.
    pub fn show_desktop(&mut self, on_desktop: Option<bool>, phone: bool) -> Result<(), Error> {
        if self.kind != Kind::Menu {
            return Ok(());
        }
        let (item, label) = (self.view.find("desktop")?, self.view.find("desktop-label")?);
        if let Some(on) = on_desktop {
            let words = match (phone, on) {
                (true, _) => "word-on-home",
                (false, true) => "word-off-desktop",
                (false, false) => "word-on-desktop",
            };
            let words = self.view.words(words)?;
            self.view.write(label, &words)?;
        }
        Ok(self.view.show(item, on_desktop.is_some())?)
    }

    /// The menu as a phone shows it (`phone`): what only a desktop does
    /// left out.
    ///
    /// # Errors
    ///
    /// Never in practice: a class's change.
    pub fn show_phone(&mut self, phone: bool) -> Result<(), Error> {
        let root = self.view.find_in(page::dom::ROOT, ".popup")?;
        Ok(self.view.document.toggle_class(root, "phone", phone)?)
    }

    /// The list made to show `downloads`, the newest first.
    ///
    /// # Errors
    ///
    /// When a file's name is too long for a document to hold.
    pub fn show_downloads(&mut self, downloads: &[Download]) -> Result<(), Error> {
        let Some((list, empty)) = self.list else {
            return Ok(());
        };
        for (_, node) in self.rows.drain(..) {
            self.view.document.release(node);
        }
        for download in downloads.iter().take(SHOWN_DOWNLOADS) {
            let row = self.row(download)?;
            self.view.document.append_child(list, row)?;
            self.rows.push((download.id, row));
        }
        self.view.show(empty, downloads.is_empty())?;
        Ok(())
    }

    /// The popup again, in `language`, as wide.
    ///
    /// # Errors
    ///
    /// As [`Popup::new`].
    pub fn translated(&self, language: Language) -> Result<Self, Error> {
        let mut popup = Self::new(self.kind, language)?;
        if self.width != WIDTH {
            popup.set_width(self.width)?;
        }
        Ok(popup)
    }

    /// The popup made `width` wide: the address field's, for its
    /// suggestions.
    ///
    /// # Errors
    ///
    /// Never in practice: a style's change.
    pub fn set_width(&mut self, width: f32) -> Result<(), Error> {
        self.width = width.max(1.0).round();
        let root = self.view.find_in(page::dom::ROOT, ".popup")?;
        self.view.document.set_style(root, "width", &format!("{}px", self.width))?;
        Ok(())
    }

    /// The suggestions shown, `selected` marked.
    ///
    /// # Errors
    ///
    /// When a title is too long for a document to hold.
    pub fn show_suggestions(
        &mut self,
        found: &[Suggestion],
        selected: Option<usize>,
    ) -> Result<(), Error> {
        let Some((list, _)) = self.list else {
            return Ok(());
        };
        for (_, node) in self.rows.drain(..) {
            self.view.document.release(node);
        }
        for (place, suggestion) in found.iter().enumerate() {
            let row = self.suggestion_row(suggestion, place, selected == Some(place))?;
            self.view.document.append_child(list, row)?;
            self.rows.push((place as u64, row));
        }
        Ok(())
    }

    /// How large the popup is drawn: its width, and the height its page
    /// lays out to.
    pub fn size(&mut self, fonts: &mut Fonts, dark: bool) -> (f32, f32) {
        let mut scratch = Canvas::new(self.width as u32, MOST_HEIGHT);
        self.view.draw(&mut scratch, fonts, dark, 1.0);
        let root = self.view.document.query_all(page::dom::ROOT, ".popup").first().copied();
        let height =
            root.and_then(|root| self.view.on_screen(root)).map_or(0.0, |rect| rect.height);
        (self.width, height.ceil().max(1.0))
    }

    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool, scale: f32) {
        self.view.draw(canvas, fonts, dark, scale);
    }

    /// What a click at a place does, by the last drawing.
    pub fn item_at(&mut self, fonts: &mut Fonts, at: (f32, f32)) -> Option<Item> {
        let (node, name) = self.view.control_at(fonts, at)?;
        let download =
            || self.rows.iter().find(|(_, row)| self.contains(*row, node)).map(|(id, _)| *id);
        let command = match name.as_str() {
            "new-tab" => Command::NewTab,
            "new-window" => Command::NewWindow,
            "new-private-window" => Command::NewPrivateWindow,
            "settings" => Command::Settings,
            "update" => Command::Update,
            "zoom-in" => Command::ZoomIn,
            "zoom-out" => Command::ZoomOut,
            "find" => Command::Find,
            "print" => Command::Print,
            "downloads" => Command::Downloads,
            "inspect" => Command::Inspect,
            "desktop" => Command::Desktop,
            "suggestion" => return download().map(|place| Item::Suggestion(place as usize)),
            "open-download" => return download().map(Item::Open),
            "show-download" => return download().map(Item::Show),
            _ => return None,
        };
        Some(Item::Command(command))
    }

    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        self.view.hover(fonts, at)
    }

    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        self.view.press(fonts, at);
    }

    /// The popup's text, an element a line: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.view.document.outline()
    }

    /// A download's row: its name, how far along it is, its folder.
    fn row(&mut self, download: &Download) -> Result<NodeId, Error> {
        let (status, class, percent) = match download.state {
            State::Going(percent) => {
                let words = self.view.words("word-going")?;
                (words.replace("{percent}", &percent.to_string()), "going", percent)
            }
            State::Done => (self.view.words("word-done")?, "finished", 100),
            State::Failed => (self.view.words("word-failed")?, "failed", 0),
        };
        let document = &mut self.view.document;
        let row = document.create_element("div")?;
        document.toggle_class(row, "download", true)?;
        document.toggle_class(row, class, true)?;
        document.set_attribute(row, "data-control", "open-download")?;
        self.view.set_markup(row, DOWNLOAD)?;
        let name = self.view.find_in(row, ".name")?;
        self.view.write(name, &download.name)?;
        let shown = self.view.find_in(row, ".status")?;
        self.view.write(shown, &status)?;
        let done = self.view.find_in(row, ".bar .done")?;
        self.view.document.set_style(done, "width", &format!("{percent}%"))?;
        Ok(row)
    }

    /// A suggestion's row: where it comes from, what it is called, where
    /// it goes.
    fn suggestion_row(
        &mut self,
        found: &Suggestion,
        place: usize,
        selected: bool,
    ) -> Result<NodeId, Error> {
        let icon = match found.source {
            Source::Search => "search",
            Source::Typed => "public",
            Source::Bookmark => "bookmark",
            Source::History => "history",
        };
        let document = &mut self.view.document;
        let row = document.create_element("div")?;
        document.toggle_class(row, "suggestion", true)?;
        document.toggle_class(row, "selected", selected)?;
        document.set_attribute(row, "data-control", "suggestion")?;
        document.set_attribute(row, "data-place", &place.to_string())?;
        self.view.set_markup(row, SUGGESTION)?;
        let (kind, title, uri) = (
            self.view.find_in(row, ".kind")?,
            self.view.find_in(row, ".title")?,
            self.view.find_in(row, ".uri")?,
        );
        self.view.write(kind, icon)?;
        self.view.write(title, &found.title)?;
        let shown = if found.source == Source::Search { "" } else { found.uri.as_str() };
        self.view.write(uri, shown)?;
        Ok(row)
    }

    /// Whether `node` is `row` or inside it.
    fn contains(&self, row: NodeId, node: NodeId) -> bool {
        let mut around = Some(node);
        while let Some(id) = around {
            if id == row {
                return true;
            }
            around = self.view.document.parent(id);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn download(id: u64, state: State) -> Download {
        let path = PathBuf::from(format!("/d/file-{id}.zip"));
        Download { id, name: format!("file-{id}.zip"), path, state }
    }

    #[test]
    fn the_menu_lays_out_to_its_items_and_finds_them() {
        let (mut menu, mut fonts) =
            (Popup::new(Kind::Menu, Language::English).unwrap(), Fonts::new());
        let (width, height) = menu.size(&mut fonts, false);
        assert!(width > 0.0 && height > 250.0 && height < 500.0, "{height}");
        let mut canvas = Canvas::new(width as u32, height as u32);
        menu.draw(&mut canvas, &mut fonts, false, 1.0);
        assert_eq!(menu.item_at(&mut fonts, (100.0, 24.0)), Some(Item::Command(Command::NewTab)));
        assert_eq!(
            menu.item_at(&mut fonts, (100.0, height - 24.0)),
            Some(Item::Command(Command::Inspect))
        );
    }

    #[test]
    fn a_phones_menu_leaves_out_what_only_a_desktop_does() {
        let (mut menu, mut fonts) =
            (Popup::new(Kind::Menu, Language::English).unwrap(), Fonts::new());
        let desktop = menu.size(&mut fonts, false).1;
        menu.show_phone(true).unwrap();
        let (width, height) = menu.size(&mut fonts, false);
        assert!(height < desktop / 2.0, "{height} of {desktop}");
        let mut canvas = Canvas::new(width as u32, height as u32);
        menu.draw(&mut canvas, &mut fonts, false, 1.0);
        assert_eq!(menu.item_at(&mut fonts, (100.0, 24.0)), Some(Item::Command(Command::NewTab)));
        let last = menu.item_at(&mut fonts, (100.0, height - 24.0));
        assert_eq!(last, Some(Item::Command(Command::Settings)));
    }

    #[test]
    fn the_list_shows_each_download_and_finds_its_folder_button() {
        let (mut list, mut fonts) =
            (Popup::new(Kind::Downloads, Language::English).unwrap(), Fonts::new());
        list.show_downloads(&[download(2, State::Going(40)), download(1, State::Done)]).unwrap();
        let outline = list.outline().join("\n");
        assert!(
            outline.contains("file-2.zip") && outline.contains("40%") && outline.contains("Done")
        );
        let (width, height) = list.size(&mut fonts, false);
        let mut canvas = Canvas::new(width as u32, height as u32);
        list.draw(&mut canvas, &mut fonts, false, 1.0);
        let first = list.view.on_screen(list.rows[0].1).unwrap();
        let middle = (first.x + 60.0, first.y + first.height / 2.0);
        assert_eq!(list.item_at(&mut fonts, middle), Some(Item::Open(2)));
        let folder = (first.right() - 24.0, first.y + first.height / 2.0);
        assert_eq!(list.item_at(&mut fonts, folder), Some(Item::Show(2)));
    }
}
