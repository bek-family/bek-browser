//! The keyboard: the browser's shortcuts wherever it is, and, while a
//! field of the bar has it — the address, or what to find — the keys that
//! edit, copy, paste, go and give up.

use super::{Effect, Focus, Outcome, Window};
use crate::address;
use crate::field::{Field, Motion};
use crate::input::{Key, Modifiers};
use crate::keys;

/// What a key did to a field.
enum Edit {
    /// Its text changed.
    Changed,
    /// Only its caret or selection moved.
    Moved,
    /// Enter: what it holds sent (Shift held, or not).
    Sent {
        shift: bool,
    },
    /// Escape: given up.
    GivenUp,
    /// Up or Down: a suggestion chosen, so many along.
    Choose(isize),
    Copy(String),
    /// Cut: copied, and its text changed.
    Cut(String),
    Paste,
}

impl Window {
    /// A key as a shortcut: taken only when it is one.
    pub(super) fn shortcut(&mut self, key: Key, modifiers: Modifiers) -> Outcome {
        match keys::command(key, modifiers) {
            Some(command) => Outcome::taken(self.command(command)),
            None => Outcome::default(),
        }
    }

    /// A key in the bar: taken by the field that has the keyboard.
    pub(super) fn key(&mut self, key: Key, modifiers: Modifiers) -> Outcome {
        let field = match self.focus {
            Focus::Address => self.address.as_mut(),
            Focus::Find => self.find.as_mut().map(|find| &mut find.field),
            Focus::Page => None,
        };
        let Some(edit) = field.map(|field| edit(field, key, modifiers)) else {
            return Outcome::default();
        };
        let effects = match (self.focus, edit) {
            (_, Edit::Moved) | (Focus::Find | Focus::Page, Edit::Choose(_)) => Vec::new(),
            (_, Edit::Copy(text)) => vec![Effect::Copy(text)],
            (Focus::Address, Edit::Changed) => self.suggest(),
            (Focus::Address, Edit::Cut(text)) => {
                let mut effects = vec![Effect::Copy(text)];
                effects.extend(self.suggest());
                effects
            }
            (Focus::Address, Edit::Choose(by)) => {
                self.choose(by);
                self.refresh_popup();
                Vec::new()
            }
            (_, Edit::Paste) => vec![Effect::Paste],
            (Focus::Address, Edit::Sent { .. }) => self.submit(),
            (Focus::Address, Edit::GivenUp) => self.leave_field(),
            (_, Edit::Sent { shift }) => self.find_again(!shift),
            (_, Edit::GivenUp) => {
                let mut effects = self.close_find();
                effects.push(Effect::FocusPage(self.tabs.current().id));
                effects
            }
            (_, Edit::Changed) => self.find_changed(),
            (_, Edit::Cut(text)) => {
                let mut effects = vec![Effect::Copy(text)];
                effects.extend(self.find_changed());
                effects
            }
        };
        Outcome::taken(effects)
    }

    /// Typed text, put in the field that has the keyboard.
    pub(super) fn type_text(&mut self, text: &str) -> Outcome {
        self.composing.clear();
        match self.focus {
            Focus::Address => {
                if let Some(field) = &mut self.address {
                    field.insert(text);
                }
                Outcome::taken(self.suggest())
            }
            Focus::Find => {
                if let Some(find) = &mut self.find {
                    find.field.insert(text);
                }
                Outcome::taken(self.find_changed())
            }
            Focus::Page => Outcome::default(),
        }
    }

    /// What the input method composes shown at the caret; what was
    /// selected goes as composing starts, since what is composed takes its
    /// place.
    pub(super) fn compose(&mut self, text: String) -> Outcome {
        let field = match self.focus {
            Focus::Address => self.address.as_mut(),
            Focus::Find => self.find.as_mut().map(|find| &mut find.field),
            Focus::Page => None,
        };
        let Some(field) = field else {
            return Outcome::default();
        };
        if self.composing.is_empty() && !text.is_empty() {
            field.insert("");
        }
        self.composing = text;
        Outcome::taken(Vec::new())
    }

    /// What was typed in the address field loaded in the tab in front, and
    /// the keyboard given back to its page; nothing for an empty field.
    fn submit(&mut self) -> Vec<Effect> {
        let text = self.address.as_ref().map(|field| field.text().to_owned()).unwrap_or_default();
        let Some(uri) =
            self.chosen().or_else(|| address::resolve_searching(&text, self.exists, self.search()))
        else {
            return Vec::new();
        };
        let tab = self.tabs.current().id;
        if let Some(shown) = self.tabs.get_mut(tab) {
            shown.address.clone_from(&uri);
        }
        let mut effects = self.load_in(tab, &uri);
        effects.extend(self.leave_field());
        effects
    }

    /// The field given up and the keyboard given back to the page.
    pub(super) fn leave_field(&mut self) -> Vec<Effect> {
        self.focus = Focus::Page;
        self.address = None;
        let mut effects = self.put_suggestions_away();
        effects.push(Effect::FocusPage(self.tabs.current().id));
        effects
    }
}

/// What `key` does to `field`.
fn edit(field: &mut Field, key: Key, modifiers: Modifiers) -> Edit {
    let motion = match (key, modifiers.control) {
        (Key::Enter, _) => return Edit::Sent { shift: modifiers.shift },
        (Key::Escape, _) => return Edit::GivenUp,
        (Key::Up, _) => return Edit::Choose(-1),
        (Key::Down, _) => return Edit::Choose(1),
        (Key::Character(letter), true) => return clipboard(field, letter),
        (Key::Backspace, _) => {
            field.backspace();
            return Edit::Changed;
        }
        (Key::Delete, _) => {
            field.delete();
            return Edit::Changed;
        }
        (Key::Left, false) => Motion::Left,
        (Key::Right, false) => Motion::Right,
        (Key::Left, true) => Motion::WordLeft,
        (Key::Right, true) => Motion::WordRight,
        (Key::Home, _) => Motion::Home,
        (Key::End, _) => Motion::End,
        _ => return Edit::Moved,
    };
    field.go(motion, modifiers.shift);
    Edit::Moved
}

/// Ctrl with a letter in a field: select all, copy, cut or paste.
fn clipboard(field: &mut Field, letter: char) -> Edit {
    let selected = field.selected().to_owned();
    match letter {
        'a' => {
            field.select_all();
            Edit::Moved
        }
        'c' if !selected.is_empty() => Edit::Copy(selected),
        'x' if !selected.is_empty() => {
            field.insert("");
            Edit::Cut(selected)
        }
        'v' => Edit::Paste,
        _ => Edit::Moved,
    }
}
