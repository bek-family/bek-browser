//! A page of the browser's own — its bar, a menu — built from markup and
//! stylesheets in `ui/`, laid out and drawn by Bek's engine as an app's
//! page is: what is at a place on it, what the pointer is over, what is
//! pressed. Its controls are elements with a `data-control` attribute.

use std::time::Instant;

use page::dom::{self, Document, Limit, NodeId, ROOT};
use page::{Flick, Images, Viewport};
use render::{Canvas, Color, Fonts, Rect};

use crate::input::Cursor;
use crate::language::Language;

/// The browser's colours, light and dark, which every page of its own
/// shares.
const TOKENS: &str = include_str!("../ui/tokens.css");
/// How far a held press may move and still click, in the page's pixels:
/// a hand's tremble, as on an app's page.
const TAP_SLOP: f32 = 6.0;

/// Why a page of the browser's own could not be built: its own files are
/// wrong.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a page's markup: {0}")]
    Markup(String),
    #[error("a page {}", .0.sentence())]
    Limit(Limit),
    #[error("a page's markup has no {0}")]
    Missing(String),
}

impl From<Limit> for Error {
    fn from(limit: Limit) -> Self {
        Error::Limit(limit)
    }
}

/// A page, where it was last drawn, and the language it speaks.
pub struct View {
    pub document: Document,
    pub images: Images,
    pub viewport: Viewport,
    pub language: Language,
    /// The press held on it, which a drag turns into scrolling, and what
    /// a drag let go while moving leaves moving on.
    held: Option<Held>,
    flick: Flick,
}

/// A press held on a page: where it went down, where it last was, and
/// whether it has been dragged far enough to scroll the page.
#[derive(Clone, Copy, Debug)]
struct Held {
    from: (f32, f32),
    last: (f32, f32),
    dragging: bool,
}

impl View {
    /// The page `markup` describes, in `language`, styled by the shared
    /// colours and then `style`.
    ///
    /// # Errors
    ///
    /// When the markup or a stylesheet is wrong.
    pub fn new(markup: &str, style: &str, language: Language) -> Result<Self, Error> {
        let mut document = Document::new();
        document.set_markup(ROOT, &language.markup(markup))?.map_err(Error::Markup)?;
        document.add_stylesheet(TOKENS)?;
        document.add_stylesheet(style)?;
        let viewport = Viewport::new(Rect::new(0.0, 0.0, 0.0, 0.0), false);
        let (held, flick) = (None, Flick::default());
        Ok(Self { document, images: Images::default(), viewport, language, held, flick })
    }

    /// The page `markup` describes again, in `language`, scrolled as this
    /// one is: built from the same markup, its elements are numbered the
    /// same.
    ///
    /// # Errors
    ///
    /// As [`View::new`].
    pub fn translated(&self, markup: &str, style: &str, language: Language) -> Result<Self, Error> {
        let mut view = Self::new(markup, style, language)?;
        view.document.scroll.clone_from(&self.document.scroll);
        Ok(view)
    }

    /// `node`'s children made what `markup` describes, in the page's
    /// language: a template's copy.
    ///
    /// # Errors
    ///
    /// When the markup is wrong, or too much for a document to hold.
    pub fn set_markup(&mut self, node: NodeId, markup: &str) -> Result<(), Error> {
        let markup = self.language.markup(markup);
        self.document.set_markup(node, &markup)?.map_err(Error::Markup)
    }

    /// The element `#id`.
    ///
    /// # Errors
    ///
    /// When the markup has none.
    pub fn find(&self, id: &str) -> Result<NodeId, Error> {
        self.document.element_by_id(id).ok_or_else(|| Error::Missing(format!("#{id}")))
    }

    /// The element `selector` finds under `scope`.
    ///
    /// # Errors
    ///
    /// When there is none.
    pub fn find_in(&self, scope: NodeId, selector: &str) -> Result<NodeId, Error> {
        let found = self.document.query_all(scope, selector).first().copied();
        found.ok_or_else(|| Error::Missing(selector.to_owned()))
    }

    /// The page drawn over the whole of `canvas`, transparent where it
    /// paints nothing, `scale` of the canvas's pixels a pixel of the
    /// page's (and of the places this view is asked about).
    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool, scale: f32) {
        let rect = Rect::new(0.0, 0.0, canvas.width() as f32, canvas.height() as f32);
        self.viewport = Viewport { scale, ..Viewport::new(rect, dark) };
        canvas.clear(Color::TRANSPARENT);
        page::draw(&mut self.document, self.viewport, canvas, fonts, &self.images);
    }

    /// The element at a place, by the last drawing.
    pub fn element_at(&mut self, fonts: &mut Fonts, at: (f32, f32)) -> Option<NodeId> {
        let scale = self.viewport.scale;
        page::element_at(&mut self.document, self.viewport, fonts, (at.0 * scale, at.1 * scale))
    }

    /// The control at a place: the nearest element there, or around it,
    /// with a `data-control`; that element, and its control's name.
    pub fn control_at(&mut self, fonts: &mut Fonts, at: (f32, f32)) -> Option<(NodeId, String)> {
        let mut node = self.element_at(fonts, at);
        while let Some(id) = node {
            if let Some(name) = self.document.get_attribute(id, "data-control") {
                return Some((id, name));
            }
            node = self.document.parent(id);
        }
        None
    }

    /// The pointer at a place (`None`: gone): what is under it shown
    /// hovered. Its look there, and whether what is under it changed.
    pub fn hover(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) -> (Cursor, bool) {
        let under = at.and_then(|at| self.element_at(fonts, at));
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

    /// What is under a place scrolled by `by`, both in the page's pixels:
    /// whether it moved.
    pub fn scroll_at(&mut self, at: (f32, f32), by: (f32, f32)) -> bool {
        let scale = self.viewport.scale;
        let (at, by) = ((at.0 * scale, at.1 * scale), (by.0 * scale, by.1 * scale));
        page::scroll_at(&mut self.document, self.viewport, at, by)
    }

    /// What is at a place shown pressed (`:active`), and held: a drag from
    /// it scrolls the page ([`View::drag`]). `None` once released. A press
    /// stops the page a drag left moving.
    pub fn press(&mut self, fonts: &mut Fonts, at: Option<(f32, f32)>) {
        self.document.pressed = at.and_then(|at| self.element_at(fonts, at));
        self.held = at.map(|at| Held { from: at, last: at, dragging: false });
        self.flick.stop();
    }

    /// The press held moved to `at` at `now`, as a finger drags a phone's
    /// page: once it has gone far enough, what is under it scrolled with
    /// it, and nothing shown pressed. `None` with nothing held; else
    /// whether the page moved.
    pub fn drag(&mut self, at: (f32, f32), now: Instant) -> Option<bool> {
        let held = self.held.as_mut()?;
        let by = (held.last.0 - at.0, held.last.1 - at.1);
        held.last = at;
        held.dragging |= (at.0 - held.from.0).hypot(at.1 - held.from.1) > TAP_SLOP;
        if !held.dragging {
            return Some(false);
        }
        let from = held.from;
        self.document.pressed = None;
        self.flick.moved(by, now);
        Some(self.scroll_at(from, by))
    }

    /// The press let go at `now`: whether it was a drag, which clicks
    /// nothing, and leaves the page moving on when it was let go moving.
    pub fn release(&mut self, now: Instant) -> bool {
        self.document.pressed = None;
        let Some(held) = self.held.take().filter(|held| held.dragging) else {
            self.flick.stop();
            return false;
        };
        self.flick.released(held.from, now, 1.0);
        true
    }

    /// The page a drag left moving moved on to `now`: whether it moved.
    pub fn fling(&mut self, now: Instant) -> bool {
        let Some((by, at)) = self.flick.step(now, 1.0) else {
            return false;
        };
        let moved = self.scroll_at(at, by);
        if !moved {
            self.flick.stop();
        }
        moved
    }

    /// When the page a drag left moving next moves, while it does.
    #[must_use]
    pub fn next_frame(&self) -> Option<Instant> {
        self.flick.next_frame()
    }

    /// Where `node` is drawn, by the last drawing, in the page's pixels.
    #[must_use]
    pub fn on_screen(&self, node: NodeId) -> Option<Rect> {
        let shown = page::on_screen(&self.document, node, self.viewport)?;
        let scale = self.viewport.scale;
        Some(Rect::new(shown.x / scale, shown.y / scale, shown.width / scale, shown.height / scale))
    }

    /// `node`'s text made `text`, left as it is when it already is: a text
    /// written again would be a new node, and what the last drawing found
    /// at a place (a press, before its release) would be gone.
    ///
    /// # Errors
    ///
    /// When the text is too long for a document to hold.
    pub fn write(&mut self, node: NodeId, text: &str) -> Result<(), Limit> {
        if self.document.text_content(node) == text {
            return Ok(());
        }
        self.document.set_text(node, text)
    }

    /// `node` shown, or hidden.
    ///
    /// # Errors
    ///
    /// Never in practice: an attribute's change.
    pub fn show(&mut self, node: NodeId, shown: bool) -> Result<(), Limit> {
        if shown {
            self.document.remove_attribute(node, "hidden")
        } else {
            self.document.set_attribute(node, "hidden", "")
        }
    }

    #[must_use]
    pub fn is_shown(&self, node: NodeId) -> bool {
        self.document.get_attribute(node, "hidden").is_none()
    }

    /// The words of `#id`: the page's own, kept in its markup so that they
    /// can be translated with it.
    ///
    /// # Errors
    ///
    /// When the markup has no such words.
    pub fn words(&self, id: &str) -> Result<String, Error> {
        Ok(self.document.text_content(self.find(id)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_press_dragged_scrolls_the_page_and_its_release_clicks_nothing() {
        let markup = r#"<div class="long" data-control="long">a</div>"#;
        let mut view = View::new(markup, ".long { height: 1000px; }", Language::English).unwrap();
        let (mut fonts, mut canvas) = (Fonts::new(), Canvas::new(200, 100));
        let now = Instant::now();
        view.draw(&mut canvas, &mut fonts, false, 1.0);
        view.press(&mut fonts, Some((50.0, 80.0)));
        assert!(view.document.pressed.is_some(), "shown pressed");
        assert_eq!(view.drag((50.0, 77.0), now), Some(false), "a tremble moves nothing");
        assert_eq!(view.drag((50.0, 40.0), now), Some(true), "a drag scrolls");
        assert!(view.document.pressed.is_none(), "and is no press");
        assert!(view.release(now + std::time::Duration::from_secs(1)), "its release is a drag's");
        assert_eq!(view.next_frame(), None, "let go still: the page stays");
        assert_eq!(view.drag((50.0, 30.0), now), None, "nothing held");
        view.draw(&mut canvas, &mut fonts, false, 1.0);
        let control = view.control_at(&mut fonts, (50.0, 50.0)).map(|(_, name)| name);
        assert_eq!(control.as_deref(), Some("long"));
        view.press(&mut fonts, Some((50.0, 50.0)));
        assert!(!view.release(now), "a tap");
    }

    #[test]
    fn a_drag_let_go_moving_leaves_the_page_moving_on_until_a_press() {
        let markup = r#"<div class="long">a</div>"#;
        let mut view = View::new(markup, ".long { height: 3000px; }", Language::English).unwrap();
        let (mut fonts, mut canvas) = (Fonts::new(), Canvas::new(200, 100));
        view.draw(&mut canvas, &mut fonts, false, 1.0);
        let (start, frame) = (Instant::now(), std::time::Duration::from_millis(16));
        view.press(&mut fonts, Some((50.0, 90.0)));
        for step in 1..=4_u32 {
            view.drag((50.0, 90.0 - 20.0 * step as f32), start + frame * step);
        }
        assert!(view.release(start + frame * 4));
        let next = view.next_frame().expect("moving on");
        assert!(view.fling(next), "it moves on");
        view.press(&mut fonts, Some((50.0, 50.0)));
        assert_eq!(view.next_frame(), None, "a press stops it");
    }
}
