//! Keys as the core knows them: the phone's Back, the few keys its own
//! keyboard sends as keys (Backspace with nothing of its own left to
//! erase, Enter), and a plugged-in keyboard's, its letters by the
//! characters they type.

use android_activity::AndroidApp;
use android_activity::input::{KeyEvent, KeyMapChar, Keycode, MetaState};
use browser::input::{Key, Modifiers};

/// What a key pressed is to the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The phone's Back.
    Back,
    /// A key, with the modifiers held.
    Key(Key, Modifiers),
    /// A character typed on a plugged-in keyboard.
    Character(char),
}

/// What `key` is to the browser; none for a key it leaves to the system
/// (the volume, the camera).
#[must_use]
pub fn pressed(app: &AndroidApp, key: &KeyEvent<'_>) -> Option<Pressed> {
    let code = key.key_code();
    if code == Keycode::Back {
        return Some(Pressed::Back);
    }
    let modifiers = modifiers(key.meta_state());
    if let Some(named) = named(code) {
        return Some(Pressed::Key(named, modifiers));
    }
    let map = app.device_key_character_map(key.device_id()).ok()?;
    // With Control or Alt held a key types nothing; its own character
    // names the shortcut.
    let meta = if modifiers.control || modifiers.alt { MetaState(0) } else { key.meta_state() };
    match map.get(code, meta).ok()? {
        KeyMapChar::Unicode(character) if modifiers.control || modifiers.alt => {
            Some(Pressed::Key(Key::Character(character.to_ascii_lowercase()), modifiers))
        }
        KeyMapChar::Unicode(character) => Some(Pressed::Character(character)),
        KeyMapChar::None | KeyMapChar::CombiningAccent(_) => None,
    }
}

/// The keys the browser names.
fn named(code: Keycode) -> Option<Key> {
    Some(match code {
        Keycode::Del => Key::Backspace,
        Keycode::ForwardDel => Key::Delete,
        Keycode::Enter | Keycode::NumpadEnter => Key::Enter,
        Keycode::Escape => Key::Escape,
        Keycode::Tab => Key::Tab,
        Keycode::DpadLeft => Key::Left,
        Keycode::DpadRight => Key::Right,
        Keycode::DpadUp => Key::Up,
        Keycode::DpadDown => Key::Down,
        Keycode::MoveHome => Key::Home,
        Keycode::MoveEnd => Key::End,
        Keycode::PageUp => Key::PageUp,
        Keycode::PageDown => Key::PageDown,
        Keycode::Insert => Key::Insert,
        Keycode::F3 => Key::F3,
        Keycode::F5 => Key::F5,
        _ => return None,
    })
}

fn modifiers(meta: MetaState) -> Modifiers {
    Modifiers { control: meta.ctrl_on(), shift: meta.shift_on(), alt: meta.alt_on() }
}
