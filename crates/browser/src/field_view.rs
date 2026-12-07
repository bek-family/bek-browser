//! A line of text a person edits, as a page of the browser's own shows it:
//! the text in runs around the selection, a caret at one end of it, what
//! an input method composes at the caret, and a placeholder while it is
//! empty. Its markup is a `.line` holding a `.run` (`.head`, `.caret.start`,
//! `.selected`, `.caret.end`, `.preedit`, `.tail`) and a `.placeholder`.

use page::dom::{Limit, NodeId};
use render::{Color, FontWeight, Fonts, Rect, TextStyle};

use crate::field::Field;
use crate::view::{Error, View};

/// How close to the line's edge the caret may come before the text moves
/// along, in pixels.
const CARET_ROOM: f32 = 8.0;
/// The text's size when its style cannot be read: `ui/chrome.css`'s.
const TEXT_SIZE: f32 = 14.0;

/// What the line shows.
#[derive(Clone, Copy, Debug)]
pub enum Shown<'a> {
    /// Text at rest: no caret, the placeholder while it is empty.
    Resting(&'a str),
    /// What is being typed, with its caret and selection, and what the
    /// input method is still composing.
    Editing(&'a Field, &'a str),
}

/// The line's elements, and how far its text is moved along.
pub struct FieldView {
    line: NodeId,
    run: NodeId,
    head: NodeId,
    caret_start: NodeId,
    selected: NodeId,
    caret_end: NodeId,
    preedit: NodeId,
    tail: NodeId,
    placeholder: NodeId,
    offset: f32,
}

impl FieldView {
    /// The line `#id` of `view`.
    ///
    /// # Errors
    ///
    /// When the markup has no such line, or it lacks a part.
    pub fn find(view: &View, id: &str) -> Result<Self, Error> {
        let line = view.find(id)?;
        let part = |selector| view.find_in(line, selector);
        Ok(Self {
            line,
            run: part(".run")?,
            head: part(".head")?,
            caret_start: part(".caret.start")?,
            selected: part(".selected")?,
            caret_end: part(".caret.end")?,
            preedit: part(".preedit")?,
            tail: part(".tail")?,
            placeholder: part(".placeholder")?,
            offset: 0.0,
        })
    }

    /// The line made to show `shown`.
    ///
    /// # Errors
    ///
    /// When the text is too long for a document to hold.
    pub fn show(&mut self, view: &mut View, shown: Shown<'_>) -> Result<(), Limit> {
        let (text, selection, caret_first, editing, composing) = match shown {
            Shown::Resting(text) => (text, text.len()..text.len(), false, false, ""),
            Shown::Editing(field, composing) => {
                let selection = field.selection();
                let caret_first = field.caret() == selection.start;
                (field.text(), selection, caret_first, true, composing)
            }
        };
        view.write(self.head, &text[..selection.start])?;
        view.write(self.selected, &text[selection.clone()])?;
        view.write(self.tail, &text[selection.end..])?;
        view.write(self.preedit, composing)?;
        view.show(self.caret_start, editing && caret_first)?;
        view.show(self.caret_end, editing && !caret_first)?;
        let empty = text.is_empty() && composing.is_empty();
        view.show(self.placeholder, empty)?;
        view.show(self.run, !empty || editing)?;
        if !editing {
            self.offset = 0.0;
            view.document.set_style(self.run, "margin-left", "0px")?;
        }
        Ok(())
    }

    /// Where the caret is drawn, by the last drawing; `None` while the
    /// line is at rest.
    #[must_use]
    pub fn caret_area(&self, view: &View) -> Option<Rect> {
        [self.caret_start, self.caret_end]
            .into_iter()
            .find_map(|node| if view.is_shown(node) { view.on_screen(node) } else { None })
    }

    /// The place in `text` (the line's, as last shown) nearest a point `x`
    /// across the page: where a click puts the caret.
    pub fn caret_at(&self, view: &View, fonts: &mut Fonts, text: &str, x: f32) -> usize {
        let Some(run) = view.on_screen(self.run) else {
            return text.len();
        };
        let size = view.document.computed(self.head).map_or(TEXT_SIZE, |style| style.font_size);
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

    /// The text moved along so that its caret is in view, by the last
    /// drawing: whether it moved (the page is then drawn again).
    pub fn follow_caret(&mut self, view: &mut View) -> bool {
        let (Some(caret), Some(line)) = (self.caret_area(view), view.on_screen(self.line)) else {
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
        view.document.set_style(self.run, "margin-left", &margin).is_ok()
    }

    /// How far the text is moved along: what a test reads.
    #[must_use]
    pub fn offset(&self) -> f32 {
        self.offset
    }
}
