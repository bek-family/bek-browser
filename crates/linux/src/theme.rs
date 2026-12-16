//! The theme ([`desk::theme`]) as the web's pages follow it.

/// `changed` told whether the browser is dark now, and each time that
/// changes; WebKit's pages told too.
pub fn follow(changed: impl Fn(bool) + 'static) {
    desk::theme::follow(move |dark| {
        tell_pages(dark);
        changed(dark);
    });
}

/// WebKit's pages told: WebKitGTK (2.52) still takes `prefers-color-scheme`
/// from the setting GTK 4.20 deprecated, and GTK no longer derives it from
/// the newer one.
#[allow(deprecated)]
fn tell_pages(dark: bool) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    if settings.is_gtk_application_prefer_dark_theme() != dark {
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
}
