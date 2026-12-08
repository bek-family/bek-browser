//! The mouse over the bar: a press picks a tab or a control, which acts
//! when released over it; a held tab drags along the strip; in a field, a
//! click places the caret, a double click selects a word, a drag a run.

use super::{Effect, Focus, Outcome, Press, Way, Window};
use crate::chrome::Control;
use crate::input::{Button, Cursor, Modifiers, Pointer};
use crate::keys::Command;
use crate::popup::Kind;
use crate::tabs::TabId;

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
                self.redraws.bar |= changed;
                Outcome::taken(self.set_cursor(cursor))
            }
        }
    }

    /// A press: on nothing (the strip's empty part), not taken, so that it
    /// drags the window.
    fn pressed(&mut self, button: Button, clicks: u32, at: (f32, f32), shift: bool) -> Outcome {
        let Some(control) = self.chrome.control_at(&mut self.fonts, at) else {
            return Outcome::default();
        };
        if control != Control::Address && self.focus == Focus::Address {
            self.focus = Focus::Page;
        }
        let mut effects = Vec::new();
        match (button, control) {
            (Button::Primary, Control::Tab(tab)) => {
                if tab != self.tabs.current().id {
                    effects.extend(self.show_tab(tab));
                }
                self.press = Some(Press::Tab { tab, from: at.0, dragging: false });
            }
            (Button::Primary, Control::Address | Control::FindField) => {
                effects.extend(self.press_field(control, clicks, at, shift));
            }
            (Button::Primary | Button::Middle, control) => {
                self.press = Some(Press::Control(control));
            }
            (Button::Secondary, _) => {}
        }
        self.chrome.press(&mut self.fonts, Some(at));
        Outcome::taken(effects)
    }

    /// A press in a field: one that does not have the keyboard takes it
    /// (the address all selected); then a click places the caret (Shift:
    /// grows the selection), a double click selects a word, a triple all.
    fn press_field(
        &mut self,
        control: Control,
        clicks: u32,
        at: (f32, f32),
        shift: bool,
    ) -> Vec<Effect> {
        let finding = control == Control::FindField;
        if !finding && self.focus != Focus::Address {
            return self.edit_address();
        }
        let mut effects = Vec::new();
        if finding && self.focus != Focus::Find {
            self.focus = Focus::Find;
            effects.push(Effect::FocusBar);
        }
        let Some(text) = self.focused_field().map(|field| field.text().to_owned()) else {
            return effects;
        };
        let place = if finding {
            self.chrome.find_caret_at(&mut self.fonts, &text, at.0)
        } else {
            self.chrome.address_caret_at(&mut self.fonts, &text, at.0)
        };
        let field = self.focused_field().expect("a field has the keyboard");
        match clicks {
            1 => {
                field.place(place, shift);
                self.press = Some(Press::Selecting);
            }
            2 => field.select_word(place),
            _ => field.select_all(),
        }
        effects
    }

    fn released(&mut self, button: Button, at: (f32, f32)) -> Outcome {
        self.chrome.press(&mut self.fonts, None);
        let Some(Press::Control(control)) = self.press.take() else {
            return Outcome::taken(Vec::new());
        };
        let under = self.chrome.control_at(&mut self.fonts, at);
        let effects =
            if under == Some(control) { self.activate(button, control) } else { Vec::new() };
        Outcome::taken(effects)
    }

    /// What a control does when clicked with `button`.
    fn activate(&mut self, button: Button, control: Control) -> Vec<Effect> {
        if button == Button::Middle {
            return match control {
                Control::Tab(tab) => self.close_tab(tab),
                _ => Vec::new(),
            };
        }
        match control {
            Control::CloseTab(tab) => self.close_tab(tab),
            Control::NewTab => self.new_tab(),
            Control::Back => self.go(Way::Back),
            Control::Forward => self.go(Way::Forward),
            Control::Reload => self.go(Way::Reload),
            Control::Stop => self.go(Way::Stop),
            Control::ZoomReset => self.command(Command::ZoomReset),
            Control::OpenAsApp => self.open_as_app(),
            Control::Bookmark => self.command(Command::Bookmark),
            Control::Menu => self.toggle_popup(Kind::Menu),
            Control::Downloads => self.toggle_popup(Kind::Downloads),
            Control::FindPrevious => self.find_again(false),
            Control::FindNext => self.find_again(true),
            Control::FindClose => self.close_find(),
            Control::Allow => self.answer(true),
            Control::Deny => self.answer(false),
            Control::Window(button) => vec![Effect::Window(button)],
            Control::Tab(_) | Control::Address | Control::FindField => Vec::new(),
        }
    }

    /// The app the page in front says is its own, opened in its tab.
    fn open_as_app(&mut self) -> Vec<Effect> {
        let tab = self.tabs.current().id;
        let Some(link) = self.tabs.current().app_link.clone() else {
            return Vec::new();
        };
        if let Some(shown) = self.tabs.get_mut(tab) {
            shown.address.clone_from(&link);
            shown.app_link = None;
        }
        let mut effects = self.load_in(tab, &link);
        effects.push(Effect::FocusPage(tab));
        effects
    }

    /// The pointer moved: what is under it hovered; a held tab dragged
    /// along the strip; a selection grown in a field.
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
        self.redraws.bar |= changed;
        Outcome::taken(self.set_cursor(cursor))
    }

    /// The tab `tab` put where the pointer is among the others: whether
    /// the order changed.
    fn drag_tab(&mut self, tab: TabId, x: f32) -> bool {
        let spans = self.chrome.tab_spans();
        let others = spans.iter().filter(|(id, _, _)| *id != tab);
        let place = others.filter(|(_, left, right)| f32::midpoint(*left, *right) < x).count();
        if self.tabs.place(tab) == Some(place) {
            return false;
        }
        self.tabs.move_to(tab, place);
        true
    }

    /// The selection grown to the pointer: whether it changed.
    fn select_to(&mut self, x: f32) -> bool {
        let finding = self.focus == Focus::Find;
        let Some(text) = self.focused_field().map(|field| field.text().to_owned()) else {
            return false;
        };
        let place = if finding {
            self.chrome.find_caret_at(&mut self.fonts, &text, x)
        } else {
            self.chrome.address_caret_at(&mut self.fonts, &text, x)
        };
        let field = self.focused_field().expect("a field has the keyboard");
        let before = field.selection();
        field.place(place, true);
        field.selection() != before
    }

    /// The field that has the keyboard.
    fn focused_field(&mut self) -> Option<&mut crate::field::Field> {
        match self.focus {
            Focus::Address => self.address.as_mut(),
            Focus::Find => self.find.as_mut().map(|find| &mut find.field),
            Focus::Page => None,
        }
    }

    fn set_cursor(&mut self, cursor: Cursor) -> Vec<Effect> {
        if cursor == self.cursor {
            return Vec::new();
        }
        self.cursor = cursor;
        vec![Effect::Cursor(cursor)]
    }
}
