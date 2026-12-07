//! The keyboard: the browser's shortcuts wherever it is, and, while the
//! address field has it, the keys that edit, copy, paste and go.

use super::{Effect, Outcome, Way, Window};
use crate::address;
use crate::field::Motion;
use crate::input::{Key, Modifiers};
use crate::keys::{self, Command};

impl Window {
    /// A key as a shortcut: taken only when it is one.
    pub(super) fn shortcut(&mut self, key: Key, modifiers: Modifiers) -> Outcome {
        match keys::command(key, modifiers) {
            Some(command) => Outcome { effects: self.command(command), handled: true },
            None => Outcome::default(),
        }
    }

    /// A key in the bar: taken while the field is being edited.
    pub(super) fn key(&mut self, key: Key, modifiers: Modifiers) -> Outcome {
        if self.editing.is_none() {
            return Outcome::default();
        }
        let effects = match key {
            Key::Enter => self.submit(),
            Key::Escape => {
                self.editing = None;
                vec![Effect::FocusPage(self.tabs.current().id)]
            }
            Key::Character(letter) if modifiers.control => self.clipboard(letter),
            _ => {
                self.move_or_delete(key, modifiers);
                Vec::new()
            }
        };
        Outcome { effects, handled: true }
    }

    /// Typed text, put in the field while it is being edited.
    pub(super) fn type_text(&mut self, text: &str) -> Outcome {
        let Some(field) = &mut self.editing else {
            return Outcome::default();
        };
        field.insert(text);
        self.composing.clear();
        Outcome { effects: Vec::new(), handled: true }
    }

    /// What the input method composes shown at the caret; what was
    /// selected goes as composing starts, since what is composed takes its
    /// place.
    pub(super) fn compose(&mut self, text: String) -> Outcome {
        let Some(field) = &mut self.editing else {
            return Outcome::default();
        };
        if self.composing.is_empty() && !text.is_empty() {
            field.insert("");
        }
        self.composing = text;
        Outcome { effects: Vec::new(), handled: true }
    }

    fn command(&mut self, command: Command) -> Vec<Effect> {
        let count = self.tabs.all().len();
        match command {
            Command::NewTab => self.new_tab(),
            Command::CloseTab => self.close_tab(self.tabs.current().id),
            Command::FocusAddress => self.edit_address(),
            Command::NextTab => {
                let tab = self.tabs.step(1);
                self.show_tab(tab)
            }
            Command::PreviousTab => {
                let tab = self.tabs.step(-1);
                self.show_tab(tab)
            }
            Command::TabAt(place) if place < count => {
                let tab = self.tabs.select_place(place);
                self.show_tab(tab)
            }
            Command::TabAt(_) => Vec::new(),
            Command::LastTab => {
                let tab = self.tabs.select_place(count - 1);
                self.show_tab(tab)
            }
            Command::Back => self.go(Way::Back),
            Command::Forward => self.go(Way::Forward),
            Command::Reload => self.go(Way::Reload),
        }
    }

    /// What was typed loaded in the tab in front, and the keyboard given
    /// back to its page; nothing for an empty field.
    fn submit(&mut self) -> Vec<Effect> {
        let text = self.editing.as_ref().map(|field| field.text().to_owned()).unwrap_or_default();
        let Some(uri) = address::resolve(&text, self.exists) else {
            return Vec::new();
        };
        self.editing = None;
        let tab = self.tabs.current().id;
        if let Some(shown) = self.tabs.get_mut(tab) {
            shown.address.clone_from(&uri);
        }
        vec![Effect::Load { tab, uri }, Effect::FocusPage(tab)]
    }

    /// Ctrl with a letter in the field: select all, copy, cut or paste.
    fn clipboard(&mut self, letter: char) -> Vec<Effect> {
        let field = self.editing.as_mut().expect("the field is being edited");
        let selected = field.selected().to_owned();
        match letter {
            'a' => field.select_all(),
            'c' if !selected.is_empty() => return vec![Effect::Copy(selected)],
            'x' if !selected.is_empty() => {
                field.insert("");
                return vec![Effect::Copy(selected)];
            }
            'v' => return vec![Effect::Paste],
            _ => {}
        }
        Vec::new()
    }

    /// The caret moved (Shift: the selection grown, Ctrl: by words), or a
    /// character taken away.
    fn move_or_delete(&mut self, key: Key, modifiers: Modifiers) {
        let field = self.editing.as_mut().expect("the field is being edited");
        let motion = match (key, modifiers.control) {
            (Key::Left, false) => Motion::Left,
            (Key::Right, false) => Motion::Right,
            (Key::Left, true) => Motion::WordLeft,
            (Key::Right, true) => Motion::WordRight,
            (Key::Home, _) => Motion::Home,
            (Key::End, _) => Motion::End,
            (Key::Backspace, _) => return field.backspace(),
            (Key::Delete, _) => return field.delete(),
            _ => return,
        };
        field.go(motion, modifiers.shift);
    }
}
