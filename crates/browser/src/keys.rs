//! The browser's keyboard shortcuts: which key does what, wherever the
//! keyboard's focus is — the address field or the page.

use crate::input::{Key, Modifiers};

/// What a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    CloseTab,
    /// The address field focused, its text all selected.
    FocusAddress,
    NextTab,
    PreviousTab,
    /// The tab at a place (0 the first) put in front.
    TabAt(usize),
    LastTab,
    Back,
    Forward,
    Reload,
}

/// The shortcut `key` with `modifiers` is, if any. These are the keys
/// other browsers give these commands, so a hand that knows one knows
/// this one.
#[must_use]
pub fn command(key: Key, modifiers: Modifiers) -> Option<Command> {
    let command = match (key, modifiers) {
        (Key::Character('t'), Modifiers::CONTROL) => Command::NewTab,
        (Key::Character('w') | Key::F4, Modifiers::CONTROL) => Command::CloseTab,
        (Key::Character('l'), Modifiers::CONTROL)
        | (Key::Character('d'), Modifiers::ALT)
        | (Key::F6, Modifiers::NONE) => Command::FocusAddress,
        (Key::Tab | Key::PageDown, Modifiers::CONTROL) => Command::NextTab,
        (Key::Tab, Modifiers::CONTROL_SHIFT) | (Key::PageUp, Modifiers::CONTROL) => {
            Command::PreviousTab
        }
        (Key::Character('9'), Modifiers::CONTROL) => Command::LastTab,
        (Key::Character(digit @ '1'..='8'), Modifiers::CONTROL) => {
            Command::TabAt(digit as usize - '1' as usize)
        }
        (Key::Left, Modifiers::ALT) => Command::Back,
        (Key::Right, Modifiers::ALT) => Command::Forward,
        (Key::F5, Modifiers::NONE) | (Key::Character('r'), Modifiers::CONTROL) => Command::Reload,
        _ => return None,
    };
    Some(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_common_shortcuts_do_what_they_do_elsewhere() {
        assert_eq!(command(Key::Character('t'), Modifiers::CONTROL), Some(Command::NewTab));
        assert_eq!(command(Key::Character('w'), Modifiers::CONTROL), Some(Command::CloseTab));
        assert_eq!(command(Key::F6, Modifiers::NONE), Some(Command::FocusAddress));
        assert_eq!(command(Key::Tab, Modifiers::CONTROL_SHIFT), Some(Command::PreviousTab));
        assert_eq!(command(Key::Left, Modifiers::ALT), Some(Command::Back));
        assert_eq!(command(Key::F5, Modifiers::NONE), Some(Command::Reload));
    }

    #[test]
    fn a_digit_picks_a_tab_by_place_and_nine_the_last() {
        assert_eq!(command(Key::Character('1'), Modifiers::CONTROL), Some(Command::TabAt(0)));
        assert_eq!(command(Key::Character('8'), Modifiers::CONTROL), Some(Command::TabAt(7)));
        assert_eq!(command(Key::Character('9'), Modifiers::CONTROL), Some(Command::LastTab));
    }

    #[test]
    fn a_letter_alone_or_with_shift_is_typing_not_a_shortcut() {
        assert_eq!(command(Key::Character('t'), Modifiers::NONE), None);
        assert_eq!(command(Key::Character('t'), Modifiers::SHIFT), None);
        assert_eq!(command(Key::Left, Modifiers::NONE), None);
    }
}
