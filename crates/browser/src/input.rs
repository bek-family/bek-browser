//! What a person does, as the browser hears it from any platform's window:
//! keys with their modifiers, and the mouse over the bar.

/// A key, as far as the browser acts on it; letters and digits by their
/// character, lower case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Enter,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Insert,
    Tab,
    PageUp,
    PageDown,
    F3,
    F4,
    F5,
    F6,
    F12,
}

/// The modifier keys held with a key or a click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    pub const NONE: Self = Self { control: false, shift: false, alt: false };
    pub const CONTROL: Self = Self { control: true, shift: false, alt: false };
    pub const SHIFT: Self = Self { control: false, shift: true, alt: false };
    pub const ALT: Self = Self { control: false, shift: false, alt: true };
    pub const CONTROL_SHIFT: Self = Self { control: true, shift: true, alt: false };
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Primary,
    Middle,
    Secondary,
}

/// What the mouse did at a place on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    /// A button pressed: the `clicks`th of quick presses in one place (2
    /// for a double click).
    Press {
        button: Button,
        clicks: u32,
    },
    Release {
        button: Button,
    },
    Move,
    /// The pointer left the bar.
    Leave,
}

/// The mouse pointer's look over the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Default,
    /// A hand, over what a click does something to.
    Pointer,
    /// An I-beam, over text that can be edited.
    Text,
}
