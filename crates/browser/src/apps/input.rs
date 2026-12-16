//! The mouse and the keyboard on an app's page, as a desktop's: a click
//! is a tap, a held button dragged is a finger dragged (scrolling,
//! swiping, and let go while moving, the page moving on), the wheel
//! scrolls, the pointer hovers. A text field edits
//! as a desktop's does (`page::Editor`): a caret put by a click, text
//! selected by dragging over it or with Shift, the arrows, Home and End,
//! Backspace and Delete, a word at a time with Control; copied, cut and
//! pasted.

use std::time::Instant;

use render::Fonts;

use super::{AppTab, State};
use crate::input::{Key, Modifiers};

/// How far a held button may move and still click, in the page's pixels: a
/// hand's tremble.
const TAP_SLOP: f32 = 6.0;

/// The menu of a text field, at the second button: what each of its
/// items does, and its words, in English.
pub const FIELD_MENU: [(page::Ability, &str); 4] = [
    (page::Ability::Cut, "Cut"),
    (page::Ability::Copy, "Copy"),
    (page::Ability::Paste, "Paste"),
    (page::Ability::SelectAll, "Select all"),
];

/// What a person does to an app's page, at places on the tab.
#[derive(Clone, Debug, PartialEq)]
pub enum AppInput {
    /// The button pressed: the `count`th press in a row in one place (2
    /// for a double click), Shift held or not.
    Press {
        at: (f32, f32),
        count: u32,
        shift: bool,
    },
    Release {
        at: (f32, f32),
    },
    /// The button's press given up, nothing tapped: a phone's system took
    /// the touch over, or it became a long press that opened a field's
    /// menu.
    Cancel,
    Move {
        at: (f32, f32),
    },
    Leave,
    /// The wheel, or two fingers on a touchpad: positive `dy` shows what is
    /// further down, in pixels.
    Scroll {
        at: (f32, f32),
        dx: f32,
        dy: f32,
    },
    Key(Key, Modifiers),
    Text(String),
    /// The clipboard's text, pasted in the field in focus.
    Paste(String),
    /// What is selected in the field in focus copied, or cut, for the
    /// clipboard; all its text selected.
    Copy,
    Cut,
    SelectAll,
    /// The second button pressed at `at`: a field's menu asked for.
    Menu {
        at: (f32, f32),
    },
    /// The page given the keyboard, or its taking away.
    Focus(bool),
}

impl AppInput {
    /// The input with its places and distances in the canvas's pixels,
    /// `device` of them a pixel of the window's.
    fn on_canvas(self, device: f32) -> Self {
        let at = |(x, y): (f32, f32)| (x * device, y * device);
        match self {
            AppInput::Press { at: place, count, shift } => {
                AppInput::Press { at: at(place), count, shift }
            }
            AppInput::Release { at: place } => AppInput::Release { at: at(place) },
            AppInput::Move { at: place } => AppInput::Move { at: at(place) },
            AppInput::Menu { at: place } => AppInput::Menu { at: at(place) },
            AppInput::Scroll { at: place, dx, dy } => {
                AppInput::Scroll { at: at(place), dx: dx * device, dy: dy * device }
            }
            other => other,
        }
    }
}

/// What the text field in focus takes, for a phone's own keyboard to
/// offer the keys for it: its `type`, or its `inputmode`, which says more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    /// A `textarea`: Enter starts a line.
    Lines,
    /// A password: the keyboard neither shows nor learns what is typed.
    Password,
    Number,
    Phone,
    Email,
    Address,
    Search,
}

impl FieldKind {
    /// The kind of an element `tag` (`input`, `textarea`) whose `type` and
    /// `inputmode` are these.
    #[must_use]
    pub fn of(tag: &str, kind: Option<&str>, mode: Option<&str>) -> Self {
        if tag == "textarea" {
            return FieldKind::Lines;
        }
        let kind = kind.unwrap_or_default().trim().to_ascii_lowercase();
        if kind == "password" {
            return FieldKind::Password;
        }
        let mode = mode.unwrap_or_default().trim().to_ascii_lowercase();
        match if mode.is_empty() { kind.as_str() } else { mode.as_str() } {
            "number" | "numeric" | "decimal" => FieldKind::Number,
            "tel" => FieldKind::Phone,
            "email" => FieldKind::Email,
            "url" => FieldKind::Address,
            "search" => FieldKind::Search,
            _ => FieldKind::Text,
        }
    }
}

/// A held button: where it went down, where it is, whether it has moved
/// far enough to be a drag, and whether it went down on a text field —
/// whose text a drag then selects; and the field in focus as it was before
/// the press, for a press given up to put it back.
#[derive(Clone, Debug)]
pub(super) struct Press {
    from: (f32, f32),
    last: (f32, f32),
    dragging: bool,
    on_field: bool,
    before: page::Editor,
}

impl AppTab {
    /// What a person did, done to the page; the app updated if it has
    /// something to answer. Whether the page changed.
    pub fn input(&mut self, input: AppInput, fonts: &mut Fonts) -> bool {
        let (viewport, input) = (self.viewport, input.on_canvas(self.device));
        let State::Running(app) = &mut self.state else {
            return false;
        };
        let mut hand = Hand {
            pressed: &mut self.pressed,
            drag: &mut self.drag,
            flick: &mut self.flick,
            editor: &mut self.editor,
            copied: &mut self.field_copied,
            document: app.page().0,
            viewport,
            fonts,
            now: Instant::now(),
        };
        let changed = hand.act(input);
        if app.wants_update(Instant::now()) {
            self.update();
        }
        self.redraw |= changed;
        changed
    }

    /// Whether the pointer is over a field text is typed in: it shows an
    /// I-beam there.
    #[must_use]
    pub fn over_text(&mut self) -> bool {
        let State::Running(app) = &mut self.state else {
            return false;
        };
        let document = app.page().0;
        let element = document.hovered.and_then(|id| document.node(id)?.element());
        element.is_some_and(|element| element.is_field() && element.input_type() != "range")
    }

    /// What the text field in focus takes; none, with no text field in
    /// focus.
    #[must_use]
    pub fn field_kind(&mut self) -> Option<FieldKind> {
        let State::Running(app) = &mut self.state else {
            return None;
        };
        let document = app.page().0;
        self.editor.follow(document, Instant::now());
        let element = document.node(self.editor.field()?)?.element()?;
        let tag = element.tag.as_str();
        Some(FieldKind::of(tag, element.attr("type"), element.attr("inputmode")))
    }

    /// What the menu of the field in focus may offer; none, with no text
    /// field in focus.
    #[must_use]
    pub fn abilities(&mut self) -> Option<Vec<page::Ability>> {
        let State::Running(app) = &mut self.state else {
            return None;
        };
        let document = app.page().0;
        self.editor.follow(document, Instant::now());
        self.editor.abilities(document)
    }
}

/// What a hand on the page acts on: the button it holds, the finger's
/// drag and the page it flicked, the field it types in, the page and where
/// it is drawn.
struct Hand<'a> {
    pressed: &'a mut Option<Press>,
    drag: &'a mut page::Drag,
    flick: &'a mut page::Flick,
    editor: &'a mut page::Editor,
    copied: &'a mut Option<String>,
    document: &'a mut page::dom::Document,
    viewport: page::Viewport,
    fonts: &'a mut Fonts,
    now: Instant,
}

impl Hand<'_> {
    /// `input` done: whether the page changed.
    fn act(&mut self, input: AppInput) -> bool {
        match input {
            AppInput::Press { at, count, shift } => self.press(at, count, shift),
            AppInput::Release { at } => self.release(at),
            AppInput::Cancel => self.cancel(),
            AppInput::Move { at } => self.moved(at),
            AppInput::Leave => self.document.hovered.take().is_some(),
            AppInput::Scroll { at, dx, dy } => {
                page::scroll_at(self.document, self.viewport, at, (dx, dy))
            }
            AppInput::Key(key, modifiers) => self.key(key, modifiers),
            AppInput::Text(text) | AppInput::Paste(text) => self.edit(page::Action::Insert(text)),
            AppInput::Copy => {
                *self.copied = self.editor.selected_text(self.document);
                false
            }
            AppInput::Cut => {
                *self.copied = self.editor.cut(self.document, self.now);
                self.copied.is_some()
            }
            AppInput::SelectAll => self.edit(page::Action::SelectAll),
            AppInput::Menu { at } => {
                let parts = (&mut *self.document, self.viewport, &mut *self.fonts);
                self.editor.context(parts, at, self.now)
            }
            AppInput::Focus(has) => {
                self.editor.set_active(has, self.now);
                true
            }
        }
    }

    /// The button pressed: on a text field, its caret put there (or its
    /// word, or all of it, selected); elsewhere, what is under it pressed.
    fn press(&mut self, at: (f32, f32), count: u32, shift: bool) -> bool {
        // A finger put down stops a page it flicked, as a phone's does.
        self.flick.stop();
        let before = self.editor.clone();
        let parts = (&mut *self.document, self.viewport, &mut *self.fonts);
        let on_field = self.editor.press(parts, at, (count, shift), self.now);
        *self.pressed = Some(Press { from: at, last: at, dragging: false, on_field, before });
        let under = page::element_at(self.document, self.viewport, self.fonts, at);
        self.document.pressed = under;
        true
    }

    /// The button let go: a tap where it was not dragged, the end of a
    /// swipe where it was; a selection dragged over a field ends there.
    fn release(&mut self, at: (f32, f32)) -> bool {
        self.document.pressed = None;
        match self.pressed.take() {
            Some(press) if press.on_field && press.dragging => false,
            Some(press) if press.dragging => {
                if let page::Drag::Scrolling { at, .. } = *self.drag {
                    self.flick.released(at, self.now, self.viewport.scale);
                }
                self.drag.released(self.document)
            }
            Some(_) => page::tap(self.document, self.viewport, self.fonts, at),
            None => false,
        };
        true
    }

    /// The pointer moved: a held button dragged once it has gone far
    /// enough — over a field's text, selecting it — else what is under
    /// the pointer hovered.
    fn moved(&mut self, at: (f32, f32)) -> bool {
        let Some(press) = self.pressed.as_mut() else {
            let under = page::element_at(self.document, self.viewport, self.fonts, at);
            return std::mem::replace(&mut self.document.hovered, under) != under;
        };
        let gone = (at.0 - press.from.0, at.1 - press.from.1);
        let begins = !press.dragging;
        press.dragging |= gone.0.hypot(gone.1) > TAP_SLOP * self.viewport.scale.max(1.0);
        if !press.dragging {
            return false;
        }
        // A drag begins with all the way gone since the press: it says the
        // way the finger goes, where its last move alone may be a tremble.
        let by = if begins { gone } else { (at.0 - press.last.0, at.1 - press.last.1) };
        press.last = at;
        if press.on_field {
            let parts = (&*self.document, self.viewport, &mut *self.fonts);
            return self.editor.drag(parts, at, self.now);
        }
        self.drag.moved(self.document, self.viewport, self.fonts, at, by);
        if let page::Drag::Scrolling { way, .. } = *self.drag {
            self.flick.moved(way.of(by), self.now);
        }
        true
    }

    /// The press given up: nothing tapped, a swipe put back, and the field
    /// in focus as it was before it — what was selected there kept for
    /// the menu a long press asks for next.
    fn cancel(&mut self) -> bool {
        self.document.pressed = None;
        match self.pressed.take() {
            Some(press) if press.dragging && !press.on_field => self.document.shift = None,
            Some(press) if !press.dragging => *self.editor = press.before,
            _ => {}
        }
        *self.drag = page::Drag::default();
        true
    }

    /// A key on the field in focus: whether it did something.
    fn key(&mut self, key: Key, modifiers: Modifiers) -> bool {
        let action = match key {
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End => {
                page::Action::Move { to: motion(key, modifiers.control), select: modifiers.shift }
            }
            Key::Backspace if modifiers.control => page::Action::Erase(page::Erase::WordBack),
            Key::Backspace => page::Action::Erase(page::Erase::Back),
            Key::Delete if modifiers.control => page::Action::Erase(page::Erase::WordForward),
            Key::Delete => page::Action::Erase(page::Erase::Forward),
            Key::Enter => page::Action::Enter,
            _ => return false,
        };
        self.edit(action)
    }

    /// `action` done to the field in focus.
    fn edit(&mut self, action: page::Action) -> bool {
        self.editor.act(self.document, self.fonts, action, self.now)
    }
}

/// Where an arrow, Home or End takes the caret: a word, or the text's
/// start or end, with Control.
fn motion(key: Key, control: bool) -> page::Motion {
    match (key, control) {
        (Key::Left, false) => page::Motion::Left,
        (Key::Left, true) => page::Motion::WordLeft,
        (Key::Right, false) => page::Motion::Right,
        (Key::Right, true) => page::Motion::WordRight,
        (Key::Up, _) => page::Motion::Up,
        (Key::Down, _) => page::Motion::Down,
        (Key::Home, false) => page::Motion::LineStart,
        (Key::Home, true) => page::Motion::Start,
        (Key::End, false) => page::Motion::LineEnd,
        _ => page::Motion::End,
    }
}
