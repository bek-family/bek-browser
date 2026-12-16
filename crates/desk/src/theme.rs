//! Light or dark: the desktop's choice, which the bar and the pages
//! follow as it changes, or the one the settings choose — or the one the
//! program was told to keep (`--theme`), so that a shot looks the same on
//! every desktop.

use std::cell::Cell;
use std::rc::Rc;

use browser::settings::Look;
use gtk::InterfaceColorScheme;

/// Which theme the program's windows show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// The desktop's, followed as it changes.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    /// The theme a `--theme` value names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "system" => Some(Theme::System),
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }
}

thread_local! {
    /// The theme `--theme` named, which the settings give way to.
    static TOLD: Cell<Theme> = const { Cell::new(Theme::System) };
}

impl From<Look> for Theme {
    fn from(look: Look) -> Self {
        match look {
            Look::System => Theme::System,
            Look::Light => Theme::Light,
            Look::Dark => Theme::Dark,
        }
    }
}

/// The theme `--theme` named: kept whatever the settings say, so that a
/// shot looks the same on every desktop.
pub fn tell(theme: Theme) {
    TOLD.set(theme);
}

/// GTK's widgets set to the settings' `look`, unless
/// `--theme` named one; the desktop's followed again for
/// [`Look::System`].
pub fn choose(look: Look) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let theme = match TOLD.get() {
        Theme::System => Theme::from(look),
        told => told,
    };
    match theme {
        Theme::Light => settings.set_gtk_interface_color_scheme(InterfaceColorScheme::Light),
        Theme::Dark => settings.set_gtk_interface_color_scheme(InterfaceColorScheme::Dark),
        Theme::System => settings.reset_property("gtk-interface-color-scheme"),
    }
}

/// `changed` told whether the program is dark now, and each time that
/// changes.
pub fn follow(changed: impl Fn(bool) + 'static) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let changed = Rc::new(move |settings: &gtk::Settings| changed(is_dark(settings)));
    let told = Rc::clone(&changed);
    settings.connect_gtk_interface_color_scheme_notify(move |settings| told(settings));
    changed(&settings);
}

fn is_dark(settings: &gtk::Settings) -> bool {
    settings.gtk_interface_color_scheme() == InterfaceColorScheme::Dark
}
