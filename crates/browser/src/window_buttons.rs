//! The window's own buttons — minimize, maximize, close — and the ends of
//! the title bar the desktop puts them at, as GTK's decoration layout
//! names them (`"close:"`, `":minimize,maximize,close"`).

/// One of the window's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

impl WindowButton {
    /// Its name, in a layout and in the bar's markup.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            WindowButton::Minimize => "minimize",
            WindowButton::Maximize => "maximize",
            WindowButton::Close => "close",
        }
    }

    /// The button a name names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "minimize" => Some(WindowButton::Minimize),
            "maximize" => Some(WindowButton::Maximize),
            "close" => Some(WindowButton::Close),
            _ => None,
        }
    }
}

/// The buttons at the start of the title bar and at its end, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowButtons {
    pub start: Vec<WindowButton>,
    pub end: Vec<WindowButton>,
}

impl Default for WindowButtons {
    /// GNOME's and Windows': all three, at the end.
    fn default() -> Self {
        Self::parse(":minimize,maximize,close")
    }
}

impl WindowButtons {
    /// The buttons a layout names; what it names that is not a button
    /// (an app menu, an icon) is left out.
    #[must_use]
    pub fn parse(layout: &str) -> Self {
        let (start, end) = layout.split_once(':').unwrap_or((layout, ""));
        let buttons = |side: &str| side.split(',').filter_map(WindowButton::named).collect();
        Self { start: buttons(start), end: buttons(end) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use WindowButton::{Close, Maximize, Minimize};

    #[test]
    fn a_layout_puts_its_buttons_at_its_ends_and_leaves_out_the_rest() {
        assert_eq!(WindowButtons::default().end, [Minimize, Maximize, Close]);
        let mac = WindowButtons::parse("close,minimize,maximize:appmenu");
        assert_eq!((mac.start, mac.end), (vec![Close, Minimize, Maximize], vec![]));
        assert_eq!(WindowButtons::parse("appmenu:close").end, [Close]);
        assert_eq!(WindowButtons::parse("").end, []);
    }
}
