//! The mouse over the bar: a press picks a tab or a control, which acts
//! when released over it; a held tab drags along the strip; in the field,
//! a click places the caret, a double click selects a word, a drag a run.

use super::{Effect, Outcome, Press, Way, Window};
use crate::chrome::Control;
use crate::input::{Button, Modifiers, Pointer};

/// How far a held tab moves before it is dragged rather than clicked, in
/// pixels: a hand's tremble less.
const DRAG: f32 = 6.0;

impl Window {
    pub(super) fn pointer(
        &mut self,
        action: Pointer,
        at: (f32, f32),
        modifiers: Modifiers,
    ) -> Outcome {
        match action {
            Pointer::Press { button, clicks } => self.pressed(button, clicks, at, modifiers.shift),
            Pointer::Release { button } => self.released(button, at),
            Pointer::Move => self.moved(at),
            Pointer::Leave => {
                let (cursor, changed) = self.chrome.hover(&mut self.fonts, None);
                self.redraw |= changed;
                Outcome { effects: self.set_cursor(cursor), handled: true }
            }
        }
    }

    /// A press: on nothing (the strip's empty part), not taken, so that it
    /// drags the window.
    fn pressed(&mut self, button: Button, clicks: u32, at: (f32, f32), shift: bool) -> Outcome {
        let Some(control) = self.chrome.control_at(&mut self.fonts, at) else {
            return Outcome::default();
        };
        if control != Control::Address {
            self.editing = None;
        }
        let mut effects = Vec::new();
        match (button, control) {
            (Button::Primary, Control::Tab(tab)) => {
                if tab != self.tabs.current().id {
                    effects.extend(self.show_tab(tab));
                }
                self.press = Some(Press::Tab { tab, from: at.0, dragging: false });
            }
            (Button::Primary, Control::Address) => {
                effects.extend(self.press_field(clicks, at, shift));
            }
            (Button::Primary | Button::Middle, control) => {
                self.press = Some(Press::Control(control));
            }
            (Button::Secondary, _) => {}
        }
        self.chrome.press(&mut self.fonts, Some(at));
        Outcome { effects, handled: true }
    }

    /// A press in the field: the first gives it the keyboard with all
    /// selected; then a click places the caret (Shift: grows the
    /// selection), a double click selects a word, a triple all.
    fn press_field(&mut self, clicks: u32, at: (f32, f32), shift: bool) -> Vec<Effect> {
        let Some(field) = &self.editing else {
            return self.edit_address();
        };
        let place = self.chrome.caret_at(&mut self.fonts, field.text(), at.0);
        let field = self.editing.as_mut().expect("the field is being edited");
        match clicks {
            1 => {
                field.place(place, shift);
                self.press = Some(Press::Selecting);
            }
            2 => field.select_word(place),
            _ => field.select_all(),
        }
        Vec::new()
    }

    fn released(&mut self, button: Button, at: (f32, f32)) -> Outcome {
        self.chrome.press(&mut self.fonts, None);
        let Some(Press::Control(control)) = self.press.take() else {
            return Outcome { effects: Vec::new(), handled: true };
        };
        let under = self.chrome.control_at(&mut self.fonts, at);
        let effects =
            if under == Some(control) { self.activate(button, control) } else { Vec::new() };
        Outcome { effects, handled: true }
    }

    /// What a control does when clicked with `button`.
    fn activate(&mut self, button: Button, control: Control) -> Vec<Effect> {
        match (button, control) {
            (Button::Middle, Control::Tab(tab)) | (Button::Primary, Control::CloseTab(tab)) => {
                self.close_tab(tab)
            }
            (Button::Primary, Control::NewTab) => self.new_tab(),
            (Button::Primary, Control::Back) => self.go(Way::Back),
            (Button::Primary, Control::Forward) => self.go(Way::Forward),
            (Button::Primary, Control::Reload) => self.go(Way::Reload),
            (Button::Primary, Control::Stop) => self.go(Way::Stop),
            (Button::Primary, Control::Window(button)) => vec![Effect::Window(button)],
            _ => Vec::new(),
        }
    }

    /// The pointer moved: what is under it hovered; a held tab dragged
    /// along the strip; a selection grown in the field.
    fn moved(&mut self, at: (f32, f32)) -> Outcome {
        let (cursor, changed) = self.chrome.hover(&mut self.fonts, Some(at));
        let moved = match self.press {
            Some(Press::Tab { tab, from, dragging }) if dragging || (at.0 - from).abs() > DRAG => {
                self.press = Some(Press::Tab { tab, from, dragging: true });
                self.drag_tab(tab, at.0)
            }
            Some(Press::Selecting) => self.select_to(at.0),
            _ => false,
        };
        if moved {
            self.refresh();
        }
        self.redraw |= changed;
        Outcome { effects: self.set_cursor(cursor), handled: true }
    }

    /// The tab `tab` put where the pointer is among the others: whether
    /// the order changed.
    fn drag_tab(&mut self, tab: crate::tabs::TabId, x: f32) -> bool {
        let spans = self.chrome.tab_spans();
        let others = spans.iter().filter(|(id, _, _)| *id != tab);
        let place = others.filter(|(_, left, right)| (left + right) / 2.0 < x).count();
        if self.tabs.place(tab) == Some(place) {
            return false;
        }
        self.tabs.move_to(tab, place);
        true
    }

    /// The selection grown to the pointer: whether it changed.
    fn select_to(&mut self, x: f32) -> bool {
        let Some(field) = &self.editing else {
            return false;
        };
        let place = self.chrome.caret_at(&mut self.fonts, field.text(), x);
        let field = self.editing.as_mut().expect("the field is being edited");
        let before = field.selection();
        field.place(place, true);
        field.selection() != before
    }

    fn set_cursor(&mut self, cursor: crate::input::Cursor) -> Vec<Effect> {
        if cursor == self.cursor {
            return Vec::new();
        }
        self.cursor = cursor;
        vec![Effect::Cursor(cursor)]
    }
}
