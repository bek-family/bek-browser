//! Where the browser's parts are on the phone's screen, in the screen's
//! pixels: the bar below the system's status bar, the page below the bar
//! down to the navigation bar — or to the keyboard's top while it is up —
//! and a popup below the control that opened it, kept on the screen.

use render::Rect;

/// What the system covers on each side of the screen, in its pixels: its
/// bars and a camera's cutout, and at the foot the keyboard while it is up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// A part of the browser a finger can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bar,
    Page,
    Popup,
}

/// The screen, and how the browser is laid out on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// How many of the screen's pixels a pixel of the browser's is: the
    /// phone's density (2.75 on a 440 dpi screen).
    pub scale: f32,
    pub insets: Insets,
    /// How tall the bar is, in the browser's pixels.
    pub bar: f32,
}

/// What a length may miss of a whole number of the browser's pixels and
/// still be one: what dividing floats loses.
const LOST: f32 = 0.001;

/// `scale` made such that `width` is a whole number of the browser's
/// pixels: Bek's engine lays a page out in whole ones, and what a fraction
/// left over at its edge would show bare ground.
#[must_use]
pub fn fitted(scale: f32, width: f32) -> f32 {
    width / (width / scale).round().max(1.0)
}

impl Layout {
    /// The bar, the whole width between the insets, below the status bar.
    #[must_use]
    pub fn bar(&self) -> Rect {
        let width = (self.width - self.insets.left - self.insets.right).max(1.0);
        Rect::new(self.insets.left, self.insets.top, width, (self.bar * self.scale).ceil())
    }

    /// The page, below the bar down to the navigation bar or the keyboard,
    /// a whole number of the browser's pixels high: less than one is left
    /// below it, which goes with the navigation bar's strip.
    #[must_use]
    pub fn page(&self) -> Rect {
        let bar = self.bar();
        let height = self.height - self.insets.bottom - bar.bottom();
        let whole = (height / self.scale + LOST).floor() * self.scale;
        Rect::new(bar.x, bar.bottom(), bar.width, whole.floor().max(1.0))
    }

    /// A popup `size` large (in the browser's pixels) opened below
    /// `anchor`, a place on the bar: below it, its right edge on the screen,
    /// no lower than the page's foot.
    #[must_use]
    pub fn popup(&self, anchor: Rect, size: (f32, f32)) -> Rect {
        let bar = self.bar();
        let width = (size.0 * self.scale).round().min(bar.width);
        let x = (bar.x + anchor.x * self.scale).min(bar.right() - width).max(bar.x).round();
        let y = (bar.y + anchor.bottom() * self.scale).round();
        let height = (size.1 * self.scale).round().min(self.page().bottom() - y).max(1.0);
        Rect::new(x, y, width, height)
    }

    /// The part at a place on the screen, the popup over the others, and
    /// the place on it in the browser's pixels.
    #[must_use]
    pub fn part_at(&self, at: (f32, f32), popup: Option<Rect>) -> Option<(Part, (f32, f32))> {
        let parts =
            [(Part::Popup, popup), (Part::Bar, Some(self.bar())), (Part::Page, Some(self.page()))];
        parts.into_iter().find_map(|(part, rect)| {
            let rect = rect.filter(|rect| rect.contains(at.0, at.1))?;
            Some((part, self.within(rect, at)))
        })
    }

    /// A place on the screen, in the browser's pixels from `rect`'s corner.
    #[must_use]
    pub fn within(&self, rect: Rect, at: (f32, f32)) -> (f32, f32) {
        ((at.0 - rect.x) / self.scale, (at.1 - rect.y) / self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone() -> Layout {
        let insets = Insets { left: 0.0, top: 80.0, right: 0.0, bottom: 120.0 };
        Layout { width: 1080.0, height: 2400.0, scale: 2.75, insets, bar: 84.0 }
    }

    #[test]
    fn the_bar_is_below_the_status_bar_and_the_page_down_to_the_navigation_bar() {
        let layout = phone();
        assert_eq!(layout.bar(), Rect::new(0.0, 80.0, 1080.0, 231.0));
        assert_eq!(layout.page(), Rect::new(0.0, 311.0, 1080.0, 2400.0 - 120.0 - 311.0));
    }

    #[test]
    fn a_page_is_a_whole_number_of_the_browsers_pixels_each_way() {
        // A 520 dpi phone, its navigation bar of three buttons.
        let scale = fitted(3.25, 1220.0);
        assert!((1220.0 / scale - 375.0).abs() < LOST && (scale - 3.25).abs() < 0.01);
        let insets = Insets { top: 130.0, bottom: 153.0, ..Insets::default() };
        let layout = Layout { width: 1220.0, height: 2712.0, scale, insets, bar: 0.0 };
        let page = layout.page();
        assert_eq!((page.width, page.height), (1220.0, (746.0 * scale).floor()));
        assert!(2712.0 - 153.0 - page.bottom() < scale);
    }

    #[test]
    fn a_popup_opens_below_its_control_and_stays_on_the_screen() {
        let layout = phone();
        let menu = Rect::new(360.0, 44.0, 34.0, 34.0);
        let popup = layout.popup(menu, (280.0, 2000.0));
        assert_eq!(popup.right(), 1080.0, "pushed back onto the screen");
        assert_eq!(popup.y, (80.0_f32 + 78.0 * 2.75).round());
        assert_eq!(popup.bottom(), layout.page().bottom(), "no lower than the page");
    }

    #[test]
    fn a_place_is_on_the_popup_over_the_bar_and_the_page_in_the_browsers_pixels() {
        let layout = phone();
        assert_eq!(layout.part_at((275.0, 107.5), None), Some((Part::Bar, (100.0, 10.0))));
        assert_eq!(layout.part_at((0.0, 311.0), None), Some((Part::Page, (0.0, 0.0))));
        let popup = Rect::new(500.0, 300.0, 500.0, 500.0);
        assert_eq!(layout.part_at((555.0, 327.5), Some(popup)), Some((Part::Popup, (20.0, 10.0))));
        assert_eq!(layout.part_at((10.0, 10.0), Some(popup)), None, "the status bar");
        assert_eq!(layout.part_at((10.0, 2390.0), None), None, "the navigation bar");
    }
}
