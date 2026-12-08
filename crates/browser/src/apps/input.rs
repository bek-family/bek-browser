//! The mouse and the keyboard on an app's page, as the phone's finger and
//! keyboard: a click is a tap, a held button dragged is a finger dragged
//! (scrolling, swiping), the wheel scrolls, the pointer hovers; typed text
//! goes to the field in focus, Backspace takes its last letter, Enter
//! sends it.

use std::time::Instant;

use render::Fonts;

use super::{AppTab, State};
use crate::input::Key;

/// How far a held button may move and still click, in pixels: a hand's
/// tremble.
const TAP_SLOP: f32 = 6.0;

/// What a person does to an app's page, at places on the tab.
#[derive(Clone, Debug, PartialEq)]
pub enum AppInput {
    Press {
        at: (f32, f32),
    },
    Release {
        at: (f32, f32),
    },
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
    Key(Key),
    Text(String),
}

impl AppInput {
    /// The input with its places and distances in the canvas's pixels,
    /// `device` of them a pixel of the window's.
    fn on_canvas(self, device: f32) -> Self {
        let at = |(x, y): (f32, f32)| (x * device, y * device);
        match self {
            AppInput::Press { at: place } => AppInput::Press { at: at(place) },
            AppInput::Release { at: place } => AppInput::Release { at: at(place) },
            AppInput::Move { at: place } => AppInput::Move { at: at(place) },
            AppInput::Scroll { at: place, dx, dy } => {
                AppInput::Scroll { at: at(place), dx: dx * device, dy: dy * device }
            }
            other => other,
        }
    }
}

/// A held button: where it went down, where it is, whether it has moved
/// far enough to be a drag.
#[derive(Clone, Copy, Debug)]
pub(super) struct Press {
    from: (f32, f32),
    last: (f32, f32),
    dragging: bool,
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
            document: app.page().0,
            viewport,
            fonts,
        };
        let changed = hand.act(input);
        if app.wants_update(Instant::now()) {
            self.update();
        }
        self.redraw |= changed;
        changed
    }
}

/// What a hand on the page acts on: the button it holds, the finger's
/// drag, the page and where it is drawn.
struct Hand<'a> {
    pressed: &'a mut Option<Press>,
    drag: &'a mut page::Drag,
    document: &'a mut page::dom::Document,
    viewport: page::Viewport,
    fonts: &'a mut Fonts,
}

impl Hand<'_> {
    /// `input` done: whether the page changed.
    fn act(&mut self, input: AppInput) -> bool {
        match input {
            AppInput::Press { at } => {
                *self.pressed = Some(Press { from: at, last: at, dragging: false });
                let under = page::element_at(self.document, self.viewport, self.fonts, at);
                self.document.pressed = under;
                true
            }
            AppInput::Release { at } => self.release(at),
            AppInput::Move { at } => self.moved(at),
            AppInput::Leave => self.document.hovered.take().is_some(),
            AppInput::Scroll { at, dx, dy } => {
                page::scroll_at(self.document, self.viewport, at, (dx, dy))
            }
            AppInput::Key(key) => key_on_field(self.document, key),
            AppInput::Text(text) => type_on_field(self.document, &text),
        }
    }

    /// The button let go: a tap where it was not dragged, the end of a
    /// swipe where it was.
    fn release(&mut self, at: (f32, f32)) -> bool {
        self.document.pressed = None;
        match self.pressed.take() {
            Some(press) if press.dragging => self.drag.released(self.document),
            Some(_) => page::tap(self.document, self.viewport, self.fonts, at),
            None => false,
        };
        true
    }

    /// The pointer moved: a held button dragged once it has gone far
    /// enough, else what is under the pointer hovered.
    fn moved(&mut self, at: (f32, f32)) -> bool {
        let Some(press) = self.pressed.as_mut() else {
            let under = page::element_at(self.document, self.viewport, self.fonts, at);
            return std::mem::replace(&mut self.document.hovered, under) != under;
        };
        let by = (at.0 - press.last.0, at.1 - press.last.1);
        press.last = at;
        press.dragging |= (at.0 - press.from.0).hypot(at.1 - press.from.1) > TAP_SLOP;
        if press.dragging {
            self.drag.moved(self.document, self.viewport, self.fonts, at, by);
        }
        press.dragging
    }
}

/// Typed text put at the end of the field in focus.
fn type_on_field(document: &mut page::dom::Document, text: &str) -> bool {
    let Some(field) = document.focused else {
        return false;
    };
    let value = document.value(field) + text;
    document.type_text(field, &value).is_ok()
}

/// Backspace or Enter on the field in focus, as a phone's keyboard has
/// them.
fn key_on_field(document: &mut page::dom::Document, key: Key) -> bool {
    let Some(field) = document.focused else {
        return false;
    };
    match key {
        Key::Backspace => {
            let mut value = document.value(field);
            value.pop();
            document.type_text(field, &value).is_ok()
        }
        Key::Enter => {
            document.submit(field);
            true
        }
        _ => false,
    }
}
