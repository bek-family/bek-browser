//! The browser's bar: the strip of tabs (the window's title bar too) over
//! the toolbar — a page of Bek's own engine written in `ui/chrome.html`,
//! `ui/tab.html` and `ui/chrome.css`, as an app's page is, and drawn as
//! the phone draws one. The bar shows what it is told and says which of
//! its controls is at a place; what a control does is the browser's.

use page::dom::{self, Document, Limit, NodeId, ROOT};
use page::{Images, Viewport};
use render::{Canvas, Color, FontWeight, Fonts, Rect, TextStyle};

use crate::address::{self, Security};
use crate::field::Field;
use crate::input::Cursor;
use crate::tabs::{Tab, TabId};
use crate::window_buttons::{WindowButton, WindowButtons};

const MARKUP: &str = include_str!("../ui/chrome.html");
const TAB: &str = include_str!("../ui/tab.html");
const STYLE: &str = include_str!("../ui/chrome.css");

/// How tall the bar is, in the page's pixels: the strip (40) over the
/// toolbar (44), as `ui/chrome.css` lays them out.
pub const HEIGHT: f32 = 84.0;
/// How tall the strip is: the part of the bar that is the title bar.
pub const STRIP: f32 = 40.0;
/// How close to the field's edge the caret may come before the text
/// moves along, in pixels.
const CARET_ROOM: f32 = 8.0;

/// Why the bar could not be built: its own files are wrong.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the bar's markup: {0}")]
    Markup(String),
    #[error("the bar {}", .0.sentence())]
    Limit(Limit),
    #[error("the bar's markup has no {0}")]
    Missing(&'static str),
}

impl From<Limit> for Error {
    fn from(limit: Limit) -> Self {
        Error::Limit(limit)
    }
}

/// What a place on the bar does when clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Tab(TabId),
    CloseTab(TabId),
    NewTab,
    Back,
    Forward,
    Reload,
    Stop,
    Address,
    Window(WindowButton),
}

/// What the address field shows.
#[derive(Clone, Copy, Debug)]
pub enum AddressView<'a> {
    /// The page's address, the field at rest; the placeholder for none.
    Page(&'a str),
    /// What is being typed, with its caret and selection, and what the
    /// input method is still composing at the caret.
    Editing(&'a Field, &'a str),
}

/// The elements of the bar the browser writes into.
struct Parts {
    tabs: NodeId,
    starts: NodeId,
    ends: NodeId,
    spare: NodeId,
    back: NodeId,
    forward: NodeId,
    reload: NodeId,
    reload_icon: NodeId,
    address: NodeId,
    security: NodeId,
    line: NodeId,
    run: NodeId,
    head: NodeId,
    caret_start: NodeId,
    selected: NodeId,
    caret_end: NodeId,
    preedit: NodeId,
    tail: NodeId,
    placeholder: NodeId,
    new_tab: NodeId,
}

/// The bar's page, the elements of it that change, and where it was last
/// drawn.
pub struct Chrome {
    document: Document,
    images: Images,
    parts: Parts,
    /// Each tab's element, in the order shown.
    tabs: Vec<(TabId, NodeId)>,
    /// How far the field's text is moved left to keep the caret in view.
    offset: f32,
    viewport: Viewport,
}

impl Chrome {
    /// The bar as its files describe it, showing no tabs yet.
    ///
    /// # Errors
    ///
    /// When its markup or stylesheet is wrong: a fault of the build, which
    /// a test catches.
    pub fn new() -> Result<Self, Error> {
        let mut document = Document::new();
        document.set_markup(ROOT, MARKUP)?.map_err(Error::Markup)?;
        document.add_stylesheet(STYLE)?;
        let parts = Parts::find(&document)?;
        let viewport = Viewport { rect: Rect::new(0.0, 0.0, 0.0, 0.0), dark: false };
        let mut chrome = Self {
            document,
            images: Images::default(),
            parts,
            tabs: Vec::new(),
            offset: 0.0,
            viewport,
        };
        chrome.show_window_buttons(&WindowButtons::default());
        Ok(chrome)
    }

    /// The strip shows `tabs` in their order, `current` in front.
    ///
    /// # Errors
    ///
    /// When a title is too long for a document to hold.
    pub fn show_tabs(&mut self, tabs: &[Tab], current: TabId) -> Result<(), Error> {
        let mut kept = Vec::with_capacity(tabs.len());
        let new_tab = self.document.text_content(self.parts.new_tab);
        for tab in tabs {
            let node = match self.tabs.iter().find(|(id, _)| *id == tab.id) {
                Some(&(_, node)) => node,
                None => self.tab_element(tab.id)?,
            };
            self.document.append_child(self.parts.tabs, node)?;
            self.document.toggle_class(node, "current", tab.id == current)?;
            if let Some(title) = self.document.query_all(node, ".title").first() {
                self.document.set_text(*title, tab.label().unwrap_or(&new_tab))?;
            }
            kept.push((tab.id, node));
        }
        for &(id, node) in &self.tabs {
            if !kept.iter().any(|(kept, _)| *kept == id) {
                self.document.release(node);
            }
        }
        self.tabs = kept;
        Ok(())
    }

    /// The toolbar's buttons: Back and Forward dimmed when they cannot go,
    /// Reload as Stop while the page loads.
    ///
    /// # Errors
    ///
    /// Never in practice: the bar's own small changes.
    pub fn show_navigation(
        &mut self,
        can_back: bool,
        can_forward: bool,
        loading: bool,
    ) -> Result<(), Error> {
        let parts = &self.parts;
        self.document.toggle_class(parts.back, "disabled", !can_back)?;
        self.document.toggle_class(parts.forward, "disabled", !can_forward)?;
        let (control, icon) = if loading { ("stop", "close") } else { ("reload", "refresh") };
        self.document.set_attribute(parts.reload, "data-control", control)?;
        self.document.set_text(parts.reload_icon, icon)?;
        Ok(())
    }

    /// The address field: the page's address at rest, or what is being
    /// typed with its caret and selection.
    ///
    /// # Errors
    ///
    /// When the address is too long for a document to hold.
    pub fn show_address(&mut self, view: AddressView<'_>) -> Result<(), Error> {
        let (text, selection, caret_first, editing, composing) = match view {
            AddressView::Page(uri) => {
                let uri = address::shown(uri);
                (uri, uri.len()..uri.len(), false, false, "")
            }
            AddressView::Editing(field, composing) => {
                let selection = field.selection();
                let caret_first = field.caret() == selection.start;
                (field.text(), selection, caret_first, true, composing)
            }
        };
        let parts = &self.parts;
        let document = &mut self.document;
        document.set_text(parts.head, &text[..selection.start])?;
        document.set_text(parts.selected, &text[selection.clone()])?;
        document.set_text(parts.tail, &text[selection.end..])?;
        document.set_text(parts.preedit, composing)?;
        show(document, parts.caret_start, editing && caret_first)?;
        show(document, parts.caret_end, editing && !caret_first)?;
        let empty = text.is_empty() && composing.is_empty();
        show(document, parts.placeholder, empty)?;
        show(document, parts.run, !empty || editing)?;
        document.toggle_class(parts.address, "focused", editing)?;
        let sign = if editing { Security::Internal } else { address::security(text) };
        document.set_text(parts.security, sign_icon(sign))?;
        if !editing {
            self.offset = 0.0;
        }
        Ok(())
    }

    /// The window's buttons, at the ends the desktop puts them.
    pub fn show_window_buttons(&mut self, buttons: &WindowButtons) {
        let parts = &self.parts;
        let all = self.document.children(parts.spare).into_iter();
        let nodes: Vec<NodeId> = all
            .chain(self.document.children(parts.starts))
            .chain(self.document.children(parts.ends))
            .collect();
        let find = |document: &Document, button: WindowButton| {
            nodes.iter().copied().find(|&node| {
                document.get_attribute(node, "data-control").as_deref() == Some(button.name())
            })
        };
        for node in &nodes {
            let _ = self.document.append_child(parts.spare, *node);
        }
        for (side, list) in [(parts.starts, &buttons.start), (parts.ends, &buttons.end)] {
            for button in list {
                if let Some(node) = find(&self.document, *button) {
                    let _ = self.document.append_child(side, node);
                }
            }
        }
    }

    /// The bar drawn over the whole of `canvas`, in the dark theme or not;
    /// the field's text moved along to keep its caret in view.
    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool) {
        let rect = Rect::new(0.0, 0.0, canvas.width() as f32, canvas.height() as f32);
        self.viewport = Viewport { rect, dark };
        self.paint(canvas, fonts);
        if self.follow_caret() {
            self.paint(canvas, fonts);
        }
    }

    /// The control at a place on the bar, by its last drawing.
    pub fn control_at(&mut self, fonts: &mut Fonts, at: (f32, f32)) -> Option<Control> {
        let mut node = page::element_at(&mut self.document, self.viewport, fonts, at);
        while let Some(id) = node {
            if let Some(control) = self.control_of(id) {
                return Some(control);
            }
            node = self.document.parent(id);
        }
        None
    }

    /// The pointer at a place on the bar (`None`: gone from it): what is
    /// under it shown hovered. The pointer's look there, and whether what
    /// is under it changed (the bar then looks different).
    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        let under =
            at.and_then(|at| page::element_at(&mut self.document, self.viewport, fonts, at));
        let changed = self.document.hovered != under;
        self.document.hovered = under;
        let cursor = under.and_then(|id| self.document.computed(id)).map(|style| style.cursor);
        let cursor = match cursor {
            Some(dom::style::Cursor::Pointer) => Cursor::Pointer,
            Some(dom::style::Cursor::Text) => Cursor::Text,
            _ => Cursor::Default,
        };
        (cursor, changed)
    }

    /// The control pressed now, shown `:active`; `None` once released.
    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        let under =
            at.and_then(|at| page::element_at(&mut self.document, self.viewport, fonts, at));
        self.document.pressed = under;
    }

    /// The place in `text` (the field's, as last shown) nearest a point
    /// `x` across the bar: where a click puts the caret.
    pub fn caret_at(&mut self, fonts: &mut Fonts, text: &str, x: f32) -> usize {
        let Some(run) = page::on_screen(&self.document, self.parts.run, self.viewport) else {
            return text.len();
        };
        let size = self.document.computed(self.parts.head).map_or(14.0, |style| style.font_size);
        let style = TextStyle::new(size, FontWeight::Regular, Color::BLACK);
        let along = x - run.x;
        let mut best = (0, along.abs());
        for (place, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
            let distance = (fonts.width(&text[..place], style) - along).abs();
            if distance < best.1 {
                best = (place, distance);
            }
        }
        best.0
    }

    /// Where the caret is drawn, by the last drawing; `None` while the field
    /// is at rest. What an input method puts its choices beside.
    #[must_use]
    pub fn caret_area(&self) -> Option<Rect> {
        let parts = &self.parts;
        [parts.caret_start, parts.caret_end].into_iter().find_map(|node| {
            let hidden = self.document.get_attribute(node, "hidden").is_some();
            if hidden { None } else { page::on_screen(&self.document, node, self.viewport) }
        })
    }

    /// Where each tab is across the bar, in the order shown, by the last
    /// drawing: what a dragged tab is placed among.
    #[must_use]
    pub fn tab_spans(&self) -> Vec<(TabId, f32, f32)> {
        let on_screen = |node| page::on_screen(&self.document, node, self.viewport);
        let spans = self.tabs.iter().filter_map(|&(id, node)| on_screen(node).map(|r| (id, r)));
        spans.map(|(id, rect)| (id, rect.x, rect.right())).collect()
    }

    /// The bar's text, an element a line: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.document.outline()
    }

    fn paint(&mut self, canvas: &mut Canvas, fonts: &mut Fonts) {
        canvas.clear(Color::TRANSPARENT);
        page::draw(&mut self.document, self.viewport, canvas, fonts, &self.images);
    }

    /// The field's text moved so its caret is in view: whether it moved.
    fn follow_caret(&mut self) -> bool {
        let line = page::on_screen(&self.document, self.parts.line, self.viewport);
        let (Some(caret), Some(line)) = (self.caret_area(), line) else {
            return false;
        };
        let mut offset = self.offset;
        if caret.x > line.right() - CARET_ROOM {
            offset += caret.x - (line.right() - CARET_ROOM);
        } else if caret.x < line.x + CARET_ROOM {
            offset = (offset - (line.x + CARET_ROOM - caret.x)).max(0.0);
        }
        if (offset - self.offset).abs() < 0.5 {
            return false;
        }
        self.offset = offset;
        let margin = format!("-{offset:.1}px");
        self.document.set_style(self.parts.run, "margin-left", &margin).is_ok()
    }

    fn tab_element(&mut self, id: TabId) -> Result<NodeId, Error> {
        let node = self.document.create_element("div")?;
        self.document.toggle_class(node, "tab", true)?;
        self.document.set_attribute(node, "data-control", "tab")?;
        self.document.set_attribute(node, "data-tab", &id.0.to_string())?;
        self.document.set_markup(node, TAB)?.map_err(Error::Markup)?;
        Ok(node)
    }

    fn control_of(&self, node: NodeId) -> Option<Control> {
        let name = self.document.get_attribute(node, "data-control")?;
        let tab = || self.tab_of(node);
        Some(match name.as_str() {
            "tab" => Control::Tab(tab()?),
            "close-tab" => Control::CloseTab(tab()?),
            "new-tab" => Control::NewTab,
            "back" => Control::Back,
            "forward" => Control::Forward,
            "reload" => Control::Reload,
            "stop" => Control::Stop,
            "address" => Control::Address,
            other => Control::Window(WindowButton::named(other)?),
        })
    }

    /// The tab `node` is in.
    fn tab_of(&self, node: NodeId) -> Option<TabId> {
        let mut around = Some(node);
        while let Some(id) = around {
            if let Some(&(tab, _)) = self.tabs.iter().find(|(_, node)| *node == id) {
                return Some(tab);
            }
            around = self.document.parent(id);
        }
        None
    }
}

impl Parts {
    fn find(document: &Document) -> Result<Self, Error> {
        let find = |id: &'static str| document.element_by_id(id).ok_or(Error::Missing(id));
        Ok(Self {
            tabs: find("tabs")?,
            starts: find("buttons-start")?,
            ends: find("buttons-end")?,
            spare: find("window-buttons")?,
            back: find("back")?,
            forward: find("forward")?,
            reload: find("reload")?,
            reload_icon: find("reload-icon")?,
            address: find("address")?,
            security: find("security")?,
            line: find("line")?,
            run: find("run")?,
            head: find("head")?,
            caret_start: find("caret-start")?,
            selected: find("selected")?,
            caret_end: find("caret-end")?,
            preedit: find("preedit")?,
            tail: find("tail")?,
            placeholder: find("placeholder")?,
            new_tab: find("word-new-tab")?,
        })
    }
}

/// `node` shown, or hidden.
fn show(document: &mut Document, node: NodeId, shown: bool) -> Result<(), Limit> {
    if shown {
        document.remove_attribute(node, "hidden")
    } else {
        document.set_attribute(node, "hidden", "")
    }
}

/// The icon the field's sign shows for a page this trusted.
fn sign_icon(security: Security) -> &'static str {
    match security {
        Security::Secure => "lock",
        Security::Insecure => "info",
        Security::Local => "description",
        Security::Internal => "search",
    }
}

#[cfg(test)]
mod tests;
