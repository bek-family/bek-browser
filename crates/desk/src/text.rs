//! The desktop's text size, which the engine's text follows.

/// `changed` told how much larger than usual the desktop draws text, now
/// and each time that changes.
pub fn follow(changed: impl Fn(f32) + 'static) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let tell = move |settings: &gtk::Settings| changed(text_scale(settings.gtk_xft_dpi()));
    tell(&settings);
    settings.connect_gtk_xft_dpi_notify(tell);
}

/// How much larger than 96 dots an inch the desktop draws text: its text
/// scaling, from Xft's DPI in 1024ths (-1, or nothing sensible: 1).
fn text_scale(xft_dpi: i32) -> f32 {
    /// What Xft's DPI is at a text scaling of 1: 96 dots, in 1024ths.
    const NORMAL: f32 = 96.0 * 1024.0;
    let scale = xft_dpi as f32 / NORMAL;
    if (0.5..=4.0).contains(&scale) { scale } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_size_is_the_desktops_where_it_says_one() {
        assert!((text_scale(96 * 1024) - 1.0).abs() < f32::EPSILON);
        assert!((text_scale(144 * 1024) - 1.5).abs() < f32::EPSILON);
        assert!((text_scale(-1) - 1.0).abs() < f32::EPSILON);
    }
}
