//! The activity's window, showing what the core draws: the bar, the page
//! in front and the popup, each drawn on a canvas of its own when the core
//! says it changed, then made into one frame — the status bar's strip in
//! the bar's colour, the navigation bar's (or the keyboard's) in the
//! page's — and copied into the window's next buffer.

use browser::Window;
use browser::tabs::TabId;
use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::NativeWindow;
use render::{Canvas, Color, Rect};

use crate::frame::{self, Frame};
use crate::layout::{Insets, Layout};

/// Bek UI's ground in each theme, under what a page leaves clear: an
/// app's column's sides, as on the desktop.
const LIGHT_GROUND: Color = Color::rgb(0xF2_F3_F7);
const DARK_GROUND: Color = Color::rgb(0x0E_0E_12);

/// A popup the core opened: below which control, how large, whether it
/// takes the keyboard, and what it shows.
pub struct Popup {
    pub anchor: Rect,
    pub size: (f32, f32),
    pub grabs: bool,
    canvas: Option<Canvas>,
}

impl Popup {
    #[must_use]
    pub fn new(anchor: Rect, size: (f32, f32), grabs: bool) -> Self {
        Self { anchor, size, grabs, canvas: None }
    }
}

/// The window, its layout, and the canvases of its parts.
#[derive(Default)]
pub struct Screen {
    window: Option<NativeWindow>,
    pub layout: Option<Layout>,
    bar: Option<Canvas>,
    page: Option<Canvas>,
    pub popup: Option<Popup>,
    frame: Option<Frame>,
    /// What the bar's and the page's canvases held when last drawn: a part
    /// drawn the same as before is not shown again.
    prints: [u64; 2],
    /// Whether something was drawn since the frame was last shown.
    changed: bool,
}

impl Screen {
    /// The window the activity made, its buffers opaque RGBA.
    pub fn attach(&mut self, window: NativeWindow) {
        let format = Some(HardwareBufferFormat::R8G8B8X8_UNORM);
        if let Err(error) = window.set_buffers_geometry(0, 0, format) {
            log::warn!("the window's buffers: {error}");
        }
        self.window = Some(window);
        self.changed = true;
    }

    /// The window gone: nothing is shown until another comes.
    pub fn detach(&mut self) {
        self.window = None;
    }

    /// The window's size, in the screen's pixels.
    #[must_use]
    pub fn size(&self) -> Option<(f32, f32)> {
        let window = self.window.as_ref()?;
        Some((window.width() as f32, window.height() as f32))
    }

    /// The screen laid out for a bar `bar` high, the system covering
    /// `insets`, at `scale`: whether that changed it.
    pub fn lay_out(&mut self, bar: f32, insets: Insets, scale: f32) -> bool {
        let Some((width, height)) = self.size() else {
            return false;
        };
        let layout = Some(Layout { width, height, scale, insets, bar });
        if layout == self.layout {
            return false;
        }
        self.layout = layout;
        self.changed = true;
        true
    }

    /// Where the open popup is on the screen.
    #[must_use]
    pub fn popup_rect(&self) -> Option<Rect> {
        let (layout, popup) = (self.layout?, self.popup.as_ref()?);
        Some(layout.popup(popup.anchor, popup.size))
    }

    /// The bar drawn again.
    pub fn draw_bar(&mut self, core: &mut Window, dark: bool) {
        let Some(layout) = self.layout else {
            return;
        };
        let canvas = sized(&mut self.bar, layout.bar());
        core.draw(canvas, dark, layout.scale);
        self.changed |= drew_anew(&mut self.prints[0], canvas);
    }

    /// The page in front drawn again: `tab`'s, which the browser draws,
    /// or the ground for a page it does not.
    pub fn draw_page(&mut self, core: &mut Window, tab: Option<TabId>, dark: bool) {
        let Some(layout) = self.layout else {
            return;
        };
        let canvas = sized(&mut self.page, layout.page());
        match tab {
            Some(tab) => core.draw_app(tab, canvas, dark, layout.scale),
            None => canvas.clear(ground(dark)),
        }
        self.changed |= drew_anew(&mut self.prints[1], canvas);
    }

    /// The app shown alone drawn where the page is.
    pub fn draw_own(&mut self, window: &mut browser::app_window::AppWindow, dark: bool) {
        let Some(layout) = self.layout else {
            return;
        };
        let canvas = sized(&mut self.page, layout.page());
        window.draw(canvas, dark, layout.scale);
        self.changed |= drew_anew(&mut self.prints[1], canvas);
    }

    /// The open popup drawn again.
    pub fn draw_popup(&mut self, core: &mut Window, dark: bool) {
        let (Some(layout), Some(rect)) = (self.layout, self.popup_rect()) else {
            return;
        };
        if let Some(popup) = &mut self.popup {
            core.draw_popup(sized(&mut popup.canvas, rect), dark, layout.scale);
        }
        self.changed = true;
    }

    /// The open popup as last drawn: where it is on the screen, and its
    /// pixels, premultiplied RGBA, the rect's size.
    #[must_use]
    pub fn popup_pixels(&self) -> Option<(Rect, &[u8])> {
        let canvas = self.popup.as_ref()?.canvas.as_ref()?;
        let rect = self.popup_rect()?;
        let drawn = Rect::new(rect.x, rect.y, canvas.width() as f32, canvas.height() as f32);
        Some((drawn, canvas.rgba()))
    }

    /// The popup closed.
    pub fn close_popup(&mut self) {
        self.changed |= self.popup.take().is_some();
    }

    /// What was drawn shown, if anything was since it last was.
    pub fn show(&mut self, dark: bool) {
        let (Some(layout), Some(window)) = (self.layout, &self.window) else {
            return;
        };
        if !self.changed {
            return;
        }
        let popup = self.popup.as_ref().and_then(|popup| {
            Some((popup.canvas.as_ref()?, layout.popup(popup.anchor, popup.size)))
        });
        let parts = Parts { bar: self.bar.as_ref(), page: self.page.as_ref(), popup };
        let (width, height) = (layout.width as usize, layout.height as usize);
        let frame = match &mut self.frame {
            Some(frame) if (frame.width(), frame.height()) == (width, height) => frame,
            kept => kept.insert(Frame::new(width, height)),
        };
        compose(frame, &layout, &parts, ground(dark));
        if copy(window, frame) {
            self.changed = false;
        }
    }
}

/// What a frame is made of.
struct Parts<'a> {
    bar: Option<&'a Canvas>,
    page: Option<&'a Canvas>,
    popup: Option<(&'a Canvas, Rect)>,
}

/// The frame made of `parts` where `layout` puts them, over `ground`.
fn compose(frame: &mut Frame, layout: &Layout, parts: &Parts<'_>, ground: Color) {
    let (bar, page) = (layout.bar(), layout.page());
    let screen = Rect::new(0.0, 0.0, layout.width, layout.height);
    // No bar (an app alone): the status bar's strip in the page's colour.
    let bar_canvas = parts.bar.filter(|_| bar.height > 0.0);
    let top = match (bar_canvas, parts.page) {
        (Some(canvas), _) | (None, Some(canvas)) => frame::shown_at(canvas, (0, 0), ground),
        (None, None) => ground,
    };
    frame.fill(Rect::new(0.0, 0.0, layout.width, bar.y), top);
    frame.fill(Rect::new(0.0, bar.y, bar.x, screen.height - bar.y), ground);
    frame.fill(Rect::new(bar.right(), bar.y, screen.right() - bar.right(), screen.height), ground);
    if let Some(canvas) = bar_canvas {
        frame.put(canvas, (bar.x, bar.y), ground);
    }
    let foot = parts.page.map_or(ground, |canvas| {
        frame::shown_at(canvas, (0, canvas.height().saturating_sub(1)), ground)
    });
    if let Some(canvas) = parts.page {
        frame.put(canvas, (page.x, page.y), ground);
    }
    frame.fill(Rect::new(page.x, page.bottom(), page.width, screen.height - page.bottom()), foot);
    if let Some((canvas, rect)) = parts.popup {
        frame.lay(canvas, (rect.x, rect.y));
    }
}

/// The frame copied into the window's next buffer: whether it was. A
/// buffer of another size (the window just resized) is left for the next
/// frame.
fn copy(window: &NativeWindow, frame: &Frame) -> bool {
    let mut buffer = match window.lock(None) {
        Ok(buffer) => buffer,
        Err(error) => {
            log::warn!("the window's buffer: {error}");
            return false;
        }
    };
    if (buffer.width(), buffer.height()) != (frame.width(), frame.height()) {
        return false;
    }
    let Some(lines) = buffer.lines() else {
        return false;
    };
    for (line, row) in lines.zip(frame.rows()) {
        line.write_copy_of_slice(row);
    }
    true
}

/// Whether `canvas` holds other pixels than it did when `print` was
/// taken of it; the print taken anew.
fn drew_anew(print: &mut u64, canvas: &Canvas) -> bool {
    let size = (u64::from(canvas.width()) << 32) | u64::from(canvas.height());
    let taken = frame::print(canvas.rgba()) ^ size;
    std::mem::replace(print, taken) != taken
}

/// The canvas kept, made again when it is not `rect`'s size.
fn sized(kept: &mut Option<Canvas>, rect: Rect) -> &mut Canvas {
    let (width, height) = (rect.width.max(1.0) as u32, rect.height.max(1.0) as u32);
    if kept.as_ref().is_none_or(|canvas| (canvas.width(), canvas.height()) != (width, height)) {
        *kept = Some(Canvas::new(width, height));
    }
    kept.as_mut().expect("a canvas was just kept")
}

fn ground(dark: bool) -> Color {
    if dark { DARK_GROUND } else { LIGHT_GROUND }
}
