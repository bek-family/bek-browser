//! The activity's window, showing what the core draws: the bar, the page
//! in front and the popup, each drawn on a canvas of its own when the core
//! says it changed. A page alone is kept by the graphics processor
//! (`gpu.rs`), sent only what changed of it, and moved there as it scrolls,
//! the strips the system's bars are over filled around it; with the bar or
//! a popup, the parts are made into one frame first. The status bar's strip
//! is in the colour of what is below it, the navigation bar's (or the
//! keyboard's) in the page's. A phone whose graphics processor cannot has
//! its frames copied into the window's buffers.

use std::time::Instant;

use browser::app_window::AppWindow;
use browser::tabs::TabId;
use browser::{Change, Window};
use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::NativeWindow;
use render::{Canvas, Cells, Color, Rect};

use crate::frame::{self, Frame};
use crate::gpu::{Gpu, Pixels};
use crate::layout::{self, Insets, Layout};
use crate::timing::{self, Part, Timing};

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

/// What the graphics processor keeps now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kept {
    #[default]
    Nothing,
    /// The page's canvas, as it was drawn last.
    Page,
    /// A frame made of several parts.
    Frame,
}

/// The window, its layout, and the canvases of its parts.
pub struct Screen {
    window: Option<NativeWindow>,
    /// The graphics processor, on a phone whose can show the frames.
    gpu: Option<Gpu>,
    kept: Kept,
    /// The window's size, in the screen's pixels.
    size: (f32, f32),
    pub layout: Option<Layout>,
    bar: Option<Canvas>,
    page: Option<Canvas>,
    pub popup: Option<Popup>,
    frame: Option<Frame>,
    /// What the bar's canvas held when last drawn: one drawn the same as
    /// before is not shown again.
    bar_print: u64,
    /// What the page's canvas was known by then, if by anything.
    page_stamp: Option<u64>,
    /// Whether something was drawn since the frame was last shown.
    changed: bool,
    /// The colour the last frame ended in, below the page.
    foot: Option<Color>,
    pub timing: Timing,
}

impl Screen {
    /// No window yet.
    pub fn new() -> Self {
        Self {
            window: None,
            gpu: Gpu::new(),
            kept: Kept::default(),
            size: (0.0, 0.0),
            layout: None,
            bar: None,
            page: None,
            popup: None,
            frame: None,
            bar_print: 0,
            page_stamp: None,
            changed: false,
            foot: None,
            timing: Timing::default(),
        }
    }

    /// `window`'s page, for the graphics processor to keep, when it does.
    pub fn keeping(&self, window: AppWindow) -> AppWindow {
        if self.gpu.is_some() { window.kept_elsewhere() } else { window }
    }

    /// The window the activity made.
    pub fn attach(&mut self, window: NativeWindow) {
        self.size = (window.width() as f32, window.height() as f32);
        if self.gpu.as_mut().is_some_and(|gpu| !gpu.attach(&window)) {
            log::warn!("the graphics processor cannot show in this window");
            self.gpu = None;
        }
        if self.gpu.is_none() {
            let format = Some(HardwareBufferFormat::R8G8B8X8_UNORM);
            if let Err(error) = window.set_buffers_geometry(0, 0, format) {
                log::warn!("the window's buffers: {error}");
            }
        }
        self.window = Some(window);
        self.changed = true;
    }

    /// Whether there is a window to show in.
    pub fn is_seen(&self) -> bool {
        self.window.is_some()
    }

    /// The window gone: nothing is shown until another comes.
    pub fn detach(&mut self) {
        if let Some(gpu) = &mut self.gpu {
            gpu.detach();
        }
        self.window = None;
    }

    /// The window's size is another, in the screen's pixels.
    pub fn resize(&mut self, window: &NativeWindow) {
        self.size = (window.width() as f32, window.height() as f32);
    }

    /// The screen laid out for a bar `bar` high, the system covering
    /// `insets`, at `scale`: whether that changed it.
    pub fn lay_out(&mut self, bar: f32, insets: Insets, scale: f32) -> bool {
        if self.window.is_none() {
            return false;
        }
        let (width, height) = self.size;
        let scale = layout::fitted(scale, (width - insets.left - insets.right).max(1.0));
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
        self.changed |= drew_anew(&mut self.bar_print, canvas);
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
        self.changed |= drew_otherwise(&mut self.page_stamp, canvas);
    }

    /// The app shown alone drawn where the page is, and what that changed
    /// told the graphics processor.
    pub fn draw_own(&mut self, window: &mut AppWindow, dark: bool) {
        let Some(layout) = self.layout else {
            return;
        };
        let canvas = sized(&mut self.page, layout.page());
        // Drawn whole, when what changes alone would be added to nothing.
        if self.kept != Kept::Page {
            canvas.clear(ground(dark));
        }
        let begun = Instant::now();
        let change = window.draw(canvas, dark, layout.scale);
        self.timing.done(Part::Draw, begun);
        if let Some(gpu) = &mut self.gpu {
            let begun = Instant::now();
            gpu.take(Pixels::from(&*canvas), &change);
            self.kept = Kept::Page;
            self.timing.done(Part::Copy, begun);
        }
        self.changed |= drew_otherwise(&mut self.page_stamp, canvas);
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

    /// What was drawn shown, if anything was since it last was: whether a
    /// frame was, waiting for the display to take one; and the colour at
    /// its foot, under the navigation bar, when that is another.
    pub fn show(&mut self, dark: bool) -> Shown {
        let (Some(layout), true, true) = (self.layout, self.window.is_some(), self.changed) else {
            return Shown::default();
        };
        let ground = ground(dark);
        let alone = layout.bar == 0.0 && self.popup.is_none() && self.kept == Kept::Page;
        let page = self.page.as_ref().filter(|_| alone);
        let (shown, foot) = match (page, &mut self.gpu) {
            (Some(page), Some(gpu)) => {
                let begun = Instant::now();
                let foot = foot_of(page, ground);
                let place = layout.page();
                let screen = (layout.width as i32, layout.height as i32);
                let strips = strips(&layout, frame::shown_at(page, (0, 0), ground), ground, foot);
                let shown = gpu.show(screen, (place.x as i32, place.y as i32), &strips);
                self.timing.done(Part::Post, begun);
                (shown, foot)
            }
            _ => self.show_frame(&layout, ground),
        };
        if shown {
            self.changed = false;
            if let Some(said) = self.timing.shown(Instant::now()) {
                log::info!(target: timing::TAG, "{said}");
            }
        }
        Shown { frame: shown, foot: (self.foot.replace(foot) != Some(foot)).then_some(foot) }
    }

    /// A frame made of the bar, the page and the popup shown: whether it
    /// was, and the colour at its foot.
    fn show_frame(&mut self, layout: &Layout, ground: Color) -> (bool, Color) {
        let popup = self.popup.as_ref().and_then(|popup| {
            Some((popup.canvas.as_ref()?, layout.popup(popup.anchor, popup.size)))
        });
        let parts = Parts { bar: self.bar.as_ref(), page: self.page.as_ref(), popup };
        let (width, height) = (layout.width as usize, layout.height as usize);
        let frame = match &mut self.frame {
            Some(frame) if (frame.width(), frame.height()) == (width, height) => frame,
            kept => kept.insert(Frame::new(width, height)),
        };
        let begun = Instant::now();
        let foot = compose(frame, layout, &parts, ground);
        self.timing.done(Part::Compose, begun);
        let begun = Instant::now();
        let Some(gpu) = &mut self.gpu else {
            let shown = self.window.as_ref().is_some_and(|window| copied(window, frame));
            self.timing.done(Part::Copy, begun);
            return (shown, foot);
        };
        let size = (width as i32, height as i32);
        let whole = Cells { x: 0, y: 0, width: width as u32, height: height as u32 };
        gpu.take(Pixels { rgba: frame.rgba(), size }, &Change { moved: None, places: vec![whole] });
        self.kept = Kept::Frame;
        self.timing.done(Part::Copy, begun);
        let begun = Instant::now();
        let shown = gpu.show(size, (0, 0), &[]);
        self.timing.done(Part::Post, begun);
        (shown, foot)
    }
}

/// What showing did: whether a frame was shown, and the colour at its foot
/// when it is another than before.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown {
    pub frame: bool,
    pub foot: Option<Color>,
}

/// What a frame is made of.
struct Parts<'a> {
    bar: Option<&'a Canvas>,
    page: Option<&'a Canvas>,
    popup: Option<(&'a Canvas, Rect)>,
}

/// The frame made of `parts` where `layout` puts them, over `ground`: the
/// colour at its foot.
fn compose(frame: &mut Frame, layout: &Layout, parts: &Parts<'_>, ground: Color) -> Color {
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
    let foot = parts.page.map_or(ground, |canvas| foot_of(canvas, ground));
    if let Some(canvas) = parts.page {
        frame.put(canvas, (page.x, page.y), ground);
    }
    frame.fill(Rect::new(page.x, page.bottom(), page.width, screen.height - page.bottom()), foot);
    if let Some((canvas, rect)) = parts.popup {
        frame.lay(canvas, (rect.x, rect.y));
    }
    foot
}

/// The colour a page's canvas ends in, over `ground`.
fn foot_of(page: &Canvas, ground: Color) -> Color {
    frame::shown_at(page, (0, page.height().saturating_sub(1)), ground)
}

/// What is around a page alone, where `layout` has it: `above` it, `ground`
/// at its sides, `below` it.
fn strips(layout: &Layout, above: Color, ground: Color, below: Color) -> [([i32; 4], Color); 4] {
    let page = layout.page();
    let (width, height) = (layout.width as i32, layout.height as i32);
    let (left, top) = (page.x as i32, page.y as i32);
    let (right, bottom) = (page.right() as i32, page.bottom() as i32);
    [
        ([0, 0, width, top], above),
        ([0, top, left, bottom - top], ground),
        ([right, top, width - right, bottom - top], ground),
        ([0, bottom, width, height - bottom], below),
    ]
}

/// `frame` copied into `window`'s next buffer, locked, and shown: whether
/// it was. A buffer of another size (the window just resized) is left for
/// the next frame.
fn copied(window: &NativeWindow, frame: &Frame) -> bool {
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
    for (number, line) in lines.enumerate() {
        line.write_copy_of_slice(frame.row(number));
    }
    true
}

/// Whether `canvas` may hold other pixels than when it was known by
/// `stamp`: what it is known by now is kept.
fn drew_otherwise(stamp: &mut Option<u64>, canvas: &Canvas) -> bool {
    let before = std::mem::replace(stamp, canvas.stamp());
    stamp.is_none() || *stamp != before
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
