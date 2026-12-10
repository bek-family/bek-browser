//! The browser's bar: the strip of tabs (the window's title bar too) over
//! the toolbar, and below it the rows that come while they are wanted —
//! finding in the page, a site's question. A page of Bek's own engine
//! written in `ui/chrome.html`, `ui/tab.html` and `ui/chrome.css`, drawn as
//! the phone draws an app's. The bar shows what it is told and says which
//! of its controls is at a place; what a control does is the browser's.

mod rows;

use page::dom::NodeId;
use render::{Bitmap, Canvas, Fonts, Rect};

use crate::address::{self, Security};
use crate::field_view::{self, FieldView};
use crate::input::Cursor;
use crate::language::Language;
use crate::prompts::Prompt;
use crate::tabs::{Tab, TabId};
pub use crate::view::Error;
use crate::view::View;
use crate::window_buttons::{WindowButton, WindowButtons};

const MARKUP: &str = include_str!("../ui/chrome.html");
const TAB: &str = include_str!("../ui/tab.html");
const STYLE: &str = include_str!("../ui/chrome.css");

/// How tall the strip and the toolbar are, in the page's pixels: the
/// strip (40) over the toolbar (44), as `ui/chrome.css` lays them out.
pub const HEIGHT: f32 = 84.0;
/// How tall the strip is: the part of the bar that is the title bar.
pub const STRIP: f32 = 40.0;
/// How tall a row below the toolbar is.
pub const ROW: f32 = 40.0;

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
    ZoomReset,
    Bookmark,
    OpenAsApp,
    Downloads,
    Menu,
    FindField,
    FindPrevious,
    FindNext,
    FindClose,
    Allow,
    Deny,
    Window(WindowButton),
}

/// What finding in the page shows: the line typed in, and how many matches
/// there are once looked for.
#[derive(Clone, Copy, Debug)]
pub struct Finding<'a> {
    pub line: field_view::Shown<'a>,
    pub matches: Option<u32>,
}

/// Everything the bar shows.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    pub tabs: &'a [Tab],
    pub current: &'a Tab,
    pub address: field_view::Shown<'a>,
    pub finding: Option<Finding<'a>>,
    pub prompt: Option<&'a Prompt>,
    /// Whether there are downloads to show, and whether their list is open.
    pub downloads: bool,
    /// Which popup is open: the button that opened it shows pressed.
    pub open: Option<Control>,
    /// Whether the page in front is kept as a bookmark.
    pub bookmarked: bool,
    pub frame: Frame,
    /// Which ways the tab in front can go: its page's own history, the
    /// addresses it showed before and after, an app's own Back.
    pub ways: crate::tabs::History,
}

/// The window the bar is the title bar of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// Whether it is a private window.
    pub private: bool,
    pub maximized: bool,
    /// Whether it is a phone's, which has one window and no desktop.
    pub phone: bool,
}

/// A tab's element, and the icon it shows.
struct TabElement {
    id: TabId,
    node: NodeId,
    /// The picture's handle, and which of the tab's icons it is.
    icon: Option<(u32, u64)>,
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
    zoom: NodeId,
    star: NodeId,
    star_icon: NodeId,
    app_link: NodeId,
    downloads: NodeId,
    menu: NodeId,
    progress: NodeId,
    progress_done: NodeId,
    maximize_icon: NodeId,
}

/// The bar's page and the elements of it that change.
pub struct Chrome {
    view: View,
    parts: Parts,
    address: FieldView,
    rows: rows::Rows,
    tabs: Vec<TabElement>,
}

impl Chrome {
    /// The bar as its files describe it, showing no tabs yet.
    ///
    /// # Errors
    ///
    /// When its markup or stylesheet is wrong: a fault of the build, which
    /// a test catches.
    pub fn new(language: Language) -> Result<Self, Error> {
        let view = View::new(MARKUP, STYLE, language)?;
        let parts = Parts::find(&view)?;
        let address = FieldView::find(&view, "address-line")?;
        let rows = rows::Rows::find(&view)?;
        let mut chrome = Self { view, parts, address, rows, tabs: Vec::new() };
        chrome.show_window_buttons(&WindowButtons::default());
        Ok(chrome)
    }

    /// The bar made to show `shown`.
    ///
    /// # Errors
    ///
    /// When a title or an address is too long for a document to hold.
    pub fn show(&mut self, shown: &Shown<'_>) -> Result<(), Error> {
        self.show_tabs(shown.tabs, shown.current.id)?;
        self.show_toolbar(shown)?;
        let editing = matches!(shown.address, field_view::Shown::Editing(..));
        self.view.document.toggle_class(self.parts.address, "focused", editing)?;
        self.address.show(&mut self.view, shown.address)?;
        let root = self.view.find_in(page::dom::ROOT, ".chrome")?;
        self.view.document.toggle_class(root, "private", shown.frame.private)?;
        self.rows.show(&mut self.view, shown.finding, shown.prompt)?;
        let icon = if shown.frame.maximized { "filter_none" } else { "crop_square" };
        self.view.write(self.parts.maximize_icon, icon)?;
        Ok(())
    }

    /// How tall the bar is, with the rows it shows now.
    #[must_use]
    pub fn height(&self) -> f32 {
        HEIGHT + ROW * self.rows.shown(&self.view) as f32
    }

    /// The window's buttons, at the ends the desktop puts them.
    pub fn show_window_buttons(&mut self, buttons: &WindowButtons) {
        let parts = &self.parts;
        let document = &mut self.view.document;
        let nodes: Vec<NodeId> = [parts.spare, parts.starts, parts.ends]
            .into_iter()
            .flat_map(|holder| document.children(holder))
            .collect();
        for node in &nodes {
            let _ = document.append_child(parts.spare, *node);
        }
        for (side, list) in [(parts.starts, &buttons.start), (parts.ends, &buttons.end)] {
            for button in list {
                let named = |node: &&NodeId| {
                    document.get_attribute(**node, "data-control").as_deref() == Some(button.name())
                };
                if let Some(&node) = nodes.iter().find(named) {
                    let _ = document.append_child(side, node);
                }
            }
        }
    }

    /// The bar drawn over the whole of `canvas`, in the dark theme or not;
    /// a field's text moved along to keep its caret in view.
    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool, scale: f32) {
        self.view.draw(canvas, fonts, dark, scale);
        let moved = self.address.follow_caret(&mut self.view);
        if self.rows.follow_caret(&mut self.view) || moved {
            self.view.draw(canvas, fonts, dark, scale);
        }
    }

    /// The control at a place on the bar, by its last drawing.
    pub fn control_at(&mut self, fonts: &mut Fonts, at: (f32, f32)) -> Option<Control> {
        let (node, name) = self.view.control_at(fonts, at)?;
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
            "zoom-reset" => Control::ZoomReset,
            "bookmark" => Control::Bookmark,
            "open-as-app" => Control::OpenAsApp,
            "downloads" => Control::Downloads,
            "menu" => Control::Menu,
            "find-field" => Control::FindField,
            "find-previous" => Control::FindPrevious,
            "find-next" => Control::FindNext,
            "find-close" => Control::FindClose,
            "prompt-allow" => Control::Allow,
            "prompt-deny" => Control::Deny,
            other => Control::Window(WindowButton::named(other)?),
        })
    }

    /// Where a control is on the bar: what a popup it opens hangs from. A
    /// button shown since the last drawing is laid out first.
    pub fn place_of(&mut self, fonts: &mut Fonts, control: Control) -> Option<Rect> {
        let node = match control {
            Control::Menu => self.parts.menu,
            Control::Downloads => self.parts.downloads,
            Control::Address => self.parts.address,
            _ => return None,
        };
        let (size, scale) = (self.view.viewport.rect, self.view.viewport.scale);
        if (size.width >= 1.0) && self.view.on_screen(node).is_none_or(|rect| rect.width < 1.0) {
            let mut scratch = Canvas::new(size.width as u32, (self.height() * scale) as u32);
            self.view.draw(&mut scratch, fonts, self.view.viewport.dark, scale);
        }
        self.view.on_screen(node).filter(|rect| rect.width >= 1.0)
    }

    /// The pointer at a place on the bar (`None`: gone from it): its look
    /// there, and whether what is under it changed.
    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        self.view.hover(fonts, at)
    }

    /// The control pressed now, shown `:active`; `None` once released.
    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        self.view.press(fonts, at);
    }

    /// The place in the address field's `text` nearest a point `x` across
    /// the bar.
    pub fn address_caret_at(&mut self, fonts: &mut Fonts, text: &str, x: f32) -> usize {
        self.address.caret_at(&self.view, fonts, text, x)
    }

    /// The place in the find field's `text` nearest a point `x`.
    pub fn find_caret_at(&mut self, fonts: &mut Fonts, text: &str, x: f32) -> usize {
        self.rows.find_caret_at(&self.view, fonts, text, x)
    }

    /// Where a field's caret is drawn; `None` while no field is edited.
    #[must_use]
    pub fn caret_area(&self) -> Option<Rect> {
        self.address.caret_area(&self.view).or_else(|| self.rows.caret_area(&self.view))
    }

    /// Where each tab is across the bar, in the order shown, by the last
    /// drawing: what a dragged tab is placed among.
    #[must_use]
    pub fn tab_spans(&self) -> Vec<(TabId, f32, f32)> {
        let spans =
            self.tabs.iter().filter_map(|tab| Some((tab.id, self.view.on_screen(tab.node)?)));
        spans.map(|(id, rect)| (id, rect.x, rect.right())).collect()
    }

    /// The bar's text, an element a line: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.view.document.outline()
    }

    /// How far the address field's text is moved along: what a test reads.
    #[must_use]
    pub fn address_offset(&self) -> f32 {
        self.address.offset()
    }

    fn show_tabs(&mut self, tabs: &[Tab], current: TabId) -> Result<(), Error> {
        let new_tab = self.view.words("word-new-tab")?;
        let mut kept = Vec::with_capacity(tabs.len());
        for tab in tabs {
            let mut element = match self.tabs.iter().position(|element| element.id == tab.id) {
                Some(place) => self.tabs.swap_remove(place),
                None => self.tab_element(tab.id)?,
            };
            let document = &mut self.view.document;
            document.append_child(self.parts.tabs, element.node)?;
            document.toggle_class(element.node, "current", tab.id == current)?;
            let title = self.view.find_in(element.node, ".title")?;
            self.view.write(title, tab.label().unwrap_or(&new_tab))?;
            self.show_icon(&mut element, tab)?;
            kept.push(element);
        }
        for gone in std::mem::replace(&mut self.tabs, kept) {
            self.view.document.release(gone.node);
        }
        Ok(())
    }

    /// A tab's site icon, or the globe while it has none.
    fn show_icon(&mut self, element: &mut TabElement, tab: &Tab) -> Result<(), Error> {
        let (globe, picture) = (
            self.view.find_in(element.node, "x-icon.favicon")?,
            self.view.find_in(element.node, "img")?,
        );
        let bitmap = tab
            .icon
            .as_ref()
            .and_then(|icon| Bitmap::from_rgba(icon.width, icon.height, icon.rgba.clone()));
        let fresh = element.icon.is_none_or(|(_, serial)| serial != tab.icon_serial);
        if let (Some(bitmap), true) = (bitmap.clone(), fresh) {
            let handle = match element.icon {
                Some((handle, _)) if self.view.images.replace(handle, bitmap.clone()) => handle,
                _ => self.view.images.insert(bitmap),
            };
            element.icon = Some((handle, tab.icon_serial));
            self.view.document.set_attribute(picture, "src", &handle.to_string())?;
        }
        self.view.show(globe, bitmap.is_none())?;
        self.view.show(picture, bitmap.is_some())?;
        Ok(())
    }

    fn show_toolbar(&mut self, shown: &Shown<'_>) -> Result<(), Error> {
        let (parts, tab) = (&self.parts, shown.current);
        let view = &mut self.view;
        view.document.toggle_class(parts.back, "disabled", !shown.ways.back)?;
        view.document.toggle_class(parts.forward, "disabled", !shown.ways.forward)?;
        let (control, icon) = if tab.loading { ("stop", "close") } else { ("reload", "refresh") };
        view.document.set_attribute(parts.reload, "data-control", control)?;
        view.write(parts.reload_icon, icon)?;
        view.document.set_style(parts.progress_done, "width", &format!("{}%", tab.progress))?;
        view.write(parts.zoom, &format!("{}%", tab.zoom))?;
        view.document.toggle_class(parts.menu, "open", shown.open == Some(Control::Menu))?;
        let downloads_open = shown.open == Some(Control::Downloads);
        view.document.toggle_class(parts.downloads, "open", downloads_open)?;
        let editing = matches!(shown.address, field_view::Shown::Editing(..));
        let sign = match address::security(&tab.address) {
            _ if editing => Security::Internal,
            // A certificate opened anyway: as little to be trusted as none.
            Security::Secure if !tab.trusted => Security::Untrusted,
            sign => sign,
        };
        view.write(parts.security, sign_icon(sign))?;
        view.show(parts.progress, tab.loading)?;
        view.show(parts.zoom, tab.zoom != crate::tabs::NORMAL_ZOOM)?;
        view.show(parts.downloads, shown.downloads)?;
        view.show(parts.app_link, tab.app_link.is_some() && !editing)?;
        let web = tab.address.starts_with("https://") || tab.address.starts_with("http://");
        view.show(parts.star, web && !editing)?;
        view.document.toggle_class(parts.star, "kept", shown.bookmarked)?;
        view.document.toggle_class(parts.star_icon, "outlined", !shown.bookmarked)?;
        Ok(())
    }

    fn tab_element(&mut self, id: TabId) -> Result<TabElement, Error> {
        let document = &mut self.view.document;
        let node = document.create_element("div")?;
        document.toggle_class(node, "tab", true)?;
        document.set_attribute(node, "data-control", "tab")?;
        document.set_attribute(node, "data-tab", &id.0.to_string())?;
        self.view.set_markup(node, TAB)?;
        Ok(TabElement { id, node, icon: None })
    }

    /// The tab `node` is in.
    fn tab_of(&self, node: NodeId) -> Option<TabId> {
        let mut around = Some(node);
        while let Some(id) = around {
            if let Some(tab) = self.tabs.iter().find(|tab| tab.node == id) {
                return Some(tab.id);
            }
            around = self.view.document.parent(id);
        }
        None
    }
}

impl Parts {
    fn find(view: &View) -> Result<Self, Error> {
        Ok(Self {
            tabs: view.find("tabs")?,
            starts: view.find("buttons-start")?,
            ends: view.find("buttons-end")?,
            spare: view.find("window-buttons")?,
            back: view.find("back")?,
            forward: view.find("forward")?,
            reload: view.find("reload")?,
            reload_icon: view.find("reload-icon")?,
            address: view.find("address")?,
            security: view.find("security")?,
            zoom: view.find("zoom")?,
            star: view.find("star")?,
            star_icon: view.find("star-icon")?,
            app_link: view.find("app-link")?,
            downloads: view.find("downloads")?,
            menu: view.find("menu")?,
            progress: view.find("progress")?,
            progress_done: view.find("progress-done")?,
            maximize_icon: view.find("maximize-icon")?,
        })
    }
}

/// The icon the field's sign shows for a page this trusted.
fn sign_icon(security: Security) -> &'static str {
    match security {
        Security::Secure => "lock",
        Security::Insecure => "info",
        Security::Untrusted => "warning",
        Security::Local => "description",
        Security::Internal => "search",
    }
}

#[cfg(test)]
mod tests;
