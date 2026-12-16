//! The keyboard, from GTK to the core: the keys it knows, and the
//! modifiers held with them.

use browser::input::{Key, Modifiers};
use gtk::gdk;
use gtk::prelude::*;

/// The key a shortcut is pressed with. With Ctrl or Alt held, a letter
/// another layout gives (Cyrillic `е` where `t` is) is read as the first
/// layout's, so that Ctrl+T opens a tab whatever the keyboard types.
#[must_use]
pub fn shortcut_key(
    controller: &gtk::EventControllerKey,
    keyval: gdk::Key,
    keycode: u32,
    modifiers: Modifiers,
) -> Option<Key> {
    let key = key(keyval)?;
    let foreign = matches!(key, Key::Character(letter) if !letter.is_ascii());
    if !(foreign && (modifiers.control || modifiers.alt)) {
        return Some(key);
    }
    let display = controller.widget().map(|widget| widget.display())?;
    let first = display
        .map_keycode(keycode)?
        .into_iter()
        .find(|(entry, _)| entry.group() == 0 && entry.level() == 0);
    first.and_then(|(_, keyval)| self::key(keyval))
}

/// The core's key for a GDK key; letters and digits lower case.
#[must_use]
pub fn key(keyval: gdk::Key) -> Option<Key> {
    let key = match keyval {
        gdk::Key::Return | gdk::Key::KP_Enter => Key::Enter,
        gdk::Key::Escape => Key::Escape,
        gdk::Key::BackSpace => Key::Backspace,
        gdk::Key::Delete | gdk::Key::KP_Delete => Key::Delete,
        gdk::Key::Left | gdk::Key::KP_Left => Key::Left,
        gdk::Key::Right | gdk::Key::KP_Right => Key::Right,
        gdk::Key::Up | gdk::Key::KP_Up => Key::Up,
        gdk::Key::Down | gdk::Key::KP_Down => Key::Down,
        gdk::Key::Home | gdk::Key::KP_Home => Key::Home,
        gdk::Key::End | gdk::Key::KP_End => Key::End,
        gdk::Key::Insert | gdk::Key::KP_Insert => Key::Insert,
        gdk::Key::Tab | gdk::Key::ISO_Left_Tab => Key::Tab,
        gdk::Key::Page_Up => Key::PageUp,
        gdk::Key::Page_Down => Key::PageDown,
        gdk::Key::F3 => Key::F3,
        gdk::Key::F4 => Key::F4,
        gdk::Key::F5 => Key::F5,
        gdk::Key::F6 => Key::F6,
        gdk::Key::F12 => Key::F12,
        other => Key::Character(other.to_lower().to_unicode()?),
    };
    Some(key)
}

/// The modifiers held, of GDK's `state`.
#[must_use]
pub fn modifiers(state: gdk::ModifierType) -> Modifiers {
    Modifiers {
        control: state.contains(gdk::ModifierType::CONTROL_MASK),
        shift: state.contains(gdk::ModifierType::SHIFT_MASK),
        alt: state.contains(gdk::ModifierType::ALT_MASK),
    }
}
