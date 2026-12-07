//! Light or dark: the desktop's choice, which the bar and the pages
//! follow as it changes, or one the browser was told to keep (`--theme`),
//! so that a shot looks the same on every desktop.

use std::rc::Rc;

use gtk::InterfaceColorScheme;

/// Which theme the browser shows.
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

/// GTK's widgets and WebKit's pages set to `theme`; `changed` told whether
/// it is dark now and each time the desktop's choice changes.
pub fn follow(theme: Theme, changed: impl Fn(bool) + 'static) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    match theme {
        Theme::Light => settings.set_gtk_interface_color_scheme(InterfaceColorScheme::Light),
        Theme::Dark => settings.set_gtk_interface_color_scheme(InterfaceColorScheme::Dark),
        Theme::System => {}
    }
    let changed = Rc::new(move |settings: &gtk::Settings| {
        let dark = is_dark(settings);
        tell_pages(settings, dark);
        changed(dark);
    });
    let told = Rc::clone(&changed);
    settings.connect_gtk_interface_color_scheme_notify(move |settings| told(settings));
    changed(&settings);
}

/// WebKit's pages told: WebKitGTK (2.52) still takes `prefers-color-scheme`
/// from the setting GTK 4.20 deprecated, and GTK no longer derives it from
/// the newer one.
#[allow(deprecated)]
fn tell_pages(settings: &gtk::Settings, dark: bool) {
    if settings.is_gtk_application_prefer_dark_theme() != dark {
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
}

fn is_dark(settings: &gtk::Settings) -> bool {
    settings.gtk_interface_color_scheme() == InterfaceColorScheme::Dark
}
