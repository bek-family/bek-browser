//! The phone's own keyboard: shown while a field has the keyboard — the
//! bar's address or what to find, or a text field of the app in front —
//! with the keys for what the field takes (an address's, a number's, a
//! password's, which the keyboard does not learn), and what is typed on it
//! handed to that field.

use std::time::Instant;

use android_activity::AndroidApp;
use android_activity::input::{ImeOptions, InputType, TextInputAction, TextInputState, TextSpan};
use browser::Event;
use browser::apps::{AppInput, FieldKind};
use browser::input::{Key, Modifiers};
use browser::tabs::TabId;

use crate::typing::{Typed, Typing};

/// The field the keyboard types in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The bar's address.
    Address,
    /// What to find in the page.
    Find,
    /// A text field of the app in `tab`.
    App(TabId, FieldKind),
}

/// The keyboard, the field it is up for, and its text as the field has it.
pub struct Keyboard {
    app: AndroidApp,
    field: Option<Field>,
    typing: Typing,
}

impl Keyboard {
    #[must_use]
    pub fn new(app: AndroidApp) -> Self {
        Self { app, field: None, typing: Typing::default() }
    }

    /// The field it types in, if one has the keyboard.
    #[must_use]
    pub fn field(&self) -> Option<Field> {
        self.field
    }

    /// The keyboard made to follow the field that has it now: shown with
    /// the keys for another, hidden for none. Whether it came, went or
    /// changed.
    pub fn follow(&mut self, field: Option<Field>) -> bool {
        if field == self.field {
            return false;
        }
        self.field = field;
        self.clear();
        match field {
            Some(field) => {
                let (kind, action, options) = editor(field);
                self.app.set_ime_editor_info(kind, action, options);
                self.app.show_soft_input(true);
            }
            None => self.app.hide_soft_input(false),
        }
        true
    }

    /// A tap where the keyboard types: the caret moved, so what it holds
    /// is no longer next to it; and the keyboard shown again, if it was put
    /// away.
    pub fn tapped(&mut self) {
        if self.field.is_some() {
            self.clear();
            self.app.show_soft_input(true);
        }
    }

    /// The keyboard's text is now `state`'s: what that types in the field.
    pub fn text(&mut self, state: &TextInputState) -> Vec<Event> {
        let Some(field) = self.field else {
            return Vec::new();
        };
        let typed = self.typing.change(&state.text, Instant::now());
        typed.into_iter().map(|typed| event(field, typed)).collect()
    }

    /// The keyboard's action key (✓, Go, Search): Enter, the field then
    /// its owner's to change.
    pub fn action(&mut self) -> Vec<Event> {
        let Some(field) = self.field else {
            return Vec::new();
        };
        self.clear();
        vec![event(field, Typed::Enter)]
    }

    /// What the keyboard holds forgotten, and the keyboard told so.
    fn clear(&mut self) {
        if self.typing.clear(Instant::now()) {
            let selection = TextSpan { start: 0, end: 0 };
            let state = TextInputState { text: String::new(), selection, compose_region: None };
            self.app.set_text_input_state(state);
        }
    }
}

/// What `typed` is to the field's owner.
#[must_use]
pub fn event(field: Field, typed: Typed) -> Event {
    let none = Modifiers::NONE;
    match (field, typed) {
        (Field::App(tab, _), typed) => {
            let input = match typed {
                Typed::Erase => AppInput::Key(Key::Backspace, none),
                Typed::Enter => AppInput::Key(Key::Enter, none),
                Typed::Text(text) => AppInput::Text(text),
            };
            Event::App { tab, input }
        }
        (_, Typed::Erase) => Event::Key { key: Key::Backspace, modifiers: none },
        (_, Typed::Enter) => Event::Key { key: Key::Enter, modifiers: none },
        (_, Typed::Text(text)) => Event::Text(text),
    }
}

/// The keys the keyboard shows for `field`: what it takes, its action
/// key, and what it may do with what is typed.
fn editor(field: Field) -> (InputType, TextInputAction, ImeOptions) {
    let text = InputType::TYPE_CLASS_TEXT;
    let prose =
        text | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES | InputType::TYPE_TEXT_FLAG_AUTO_CORRECT;
    let address = text | InputType::TYPE_TEXT_VARIATION_URI;
    // In landscape too, the page stays in sight: no full-screen editor.
    let options = ImeOptions::IME_FLAG_NO_FULLSCREEN | ImeOptions::IMG_FLAG_NO_EXTRACT_UI;
    let kind = match field {
        Field::Address => return (address, TextInputAction::Go, options),
        Field::Find => return (text, TextInputAction::Search, options),
        Field::App(_, kind) => kind,
    };
    match kind {
        FieldKind::Text => (prose, TextInputAction::Done, options),
        FieldKind::Lines => (
            prose | InputType::TYPE_TEXT_FLAG_MULTI_LINE,
            TextInputAction::None,
            options | ImeOptions::IME_FLAG_NO_ENTER_ACTION,
        ),
        FieldKind::Password => (
            text | InputType::TYPE_TEXT_VARIATION_PASSWORD,
            TextInputAction::Done,
            options | ImeOptions::IME_FLAG_NO_PERSONALIZED_LEARNING,
        ),
        FieldKind::Number => (
            InputType::TYPE_CLASS_NUMBER
                | InputType::TYPE_NUMBER_FLAG_SIGNED
                | InputType::TYPE_NUMBER_FLAG_DECIMAL,
            TextInputAction::Done,
            options,
        ),
        FieldKind::Phone => (InputType::TYPE_CLASS_PHONE, TextInputAction::Done, options),
        FieldKind::Email => {
            (text | InputType::TYPE_TEXT_VARIATION_EMAIL_ADDRESS, TextInputAction::Done, options)
        }
        FieldKind::Address => (address, TextInputAction::Go, options),
        FieldKind::Search => (text, TextInputAction::Search, options),
    }
}
