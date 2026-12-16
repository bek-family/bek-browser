//! The frame shown on the screen, made of what the core draws: the bar,
//! the page and the popup, each a canvas put where the layout says. The
//! frame is opaque: a canvas's transparent pixels show the browser's
//! ground, a popup's show what is under it.

use render::{Canvas, Color, Rect};

/// The screen's pixels, RGBA, every one opaque.
pub struct Frame {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Frame {
    /// A black frame `width` by `height`.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        let mut rgba = vec![0; width * height * 4];
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Self { width, height, rgba }
    }

    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// The frame's pixels, a row after another.
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// The frame's row `number`, the first the top one.
    #[must_use]
    pub fn row(&self, number: usize) -> &[u8] {
        let stride = self.width * 4;
        &self.rgba[number * stride..(number + 1) * stride]
    }

    /// `rect` filled with `color`, made opaque.
    pub fn fill(&mut self, rect: Rect, color: Color) {
        let pixel = [color.red, color.green, color.blue, 255];
        let (columns, rows) = self.span(rect);
        for row in rows {
            let start = (row * self.width + columns.start) * 4;
            let end = (row * self.width + columns.end) * 4;
            for target in self.rgba[start..end].as_chunks_mut::<4>().0 {
                *target = pixel;
            }
        }
    }

    /// `canvas` put with its corner at `at`, over `ground`: where the
    /// canvas is not opaque, the ground shows through.
    pub fn put(&mut self, canvas: &Canvas, at: (f32, f32), ground: Color) {
        self.fill(Rect::new(at.0, at.1, canvas.width() as f32, canvas.height() as f32), ground);
        self.lay(canvas, at);
    }

    /// `canvas` laid with its corner at `at` over what the frame shows
    /// there: a popup, its shadow over the page.
    pub fn lay(&mut self, canvas: &Canvas, at: (f32, f32)) {
        let (width, height) = (canvas.width() as f32, canvas.height() as f32);
        let (columns, rows) = self.span(Rect::new(at.0, at.1, width, height));
        let (left, top) = (at.0.round() as isize, at.1.round() as isize);
        let stride = canvas.width() as usize * 4;
        for row in rows {
            let from = (row as isize - top) as usize * stride;
            let first = (columns.start as isize - left) as usize * 4;
            let source = &canvas.rgba()[from + first..from + first + columns.len() * 4];
            let start = (row * self.width + columns.start) * 4;
            let target = &mut self.rgba[start..start + columns.len() * 4];
            over(target, source);
        }
    }

    /// The columns and the rows of the frame `rect` covers.
    fn span(&self, rect: Rect) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let clamp = |value: f32, most: usize| (value.round().max(0.0) as usize).min(most);
        let columns = clamp(rect.x, self.width)..clamp(rect.right(), self.width);
        let rows = clamp(rect.y, self.height)..clamp(rect.bottom(), self.height);
        (columns, rows)
    }
}

/// Premultiplied `source` pixels laid over opaque `target` ones.
fn over(target: &mut [u8], source: &[u8]) {
    for (target, source) in target.as_chunks_mut::<4>().0.iter_mut().zip(source.as_chunks::<4>().0)
    {
        let alpha = source[3];
        if alpha == 255 {
            target[..3].copy_from_slice(&source[..3]);
        } else if alpha > 0 {
            let keep = u16::from(255 - alpha);
            for channel in 0..3 {
                let under = (u16::from(target[channel]) * keep + 127) / 255;
                target[channel] = (u16::from(source[channel]) + under).min(255) as u8;
            }
        }
    }
}

/// A print of `bytes`, which other bytes are all but sure not to share:
/// what tells a canvas drawn again the same from one drawn otherwise, at
/// far less than the cost of showing it.
#[must_use]
pub fn print(bytes: &[u8]) -> u64 {
    // FNV-1a's prime, over eight bytes at a time.
    const PRIME: u64 = 0x0000_0100_0000_01B3;
    let (words, rest) = bytes.as_chunks::<8>();
    let mut print = 0xCBF2_9CE4_8422_2325_u64;
    for word in words.iter().chain(std::iter::once(&pad(rest))) {
        print = (print ^ u64::from_le_bytes(*word)).wrapping_mul(PRIME).rotate_left(29);
    }
    print
}

/// The last bytes, fewer than eight, padded to eight.
fn pad(rest: &[u8]) -> [u8; 8] {
    let mut word = [0; 8];
    word[..rest.len()].copy_from_slice(rest);
    word
}

/// The colour of `canvas`'s pixel at `at`, as it shows over `ground`.
#[must_use]
pub fn shown_at(canvas: &Canvas, at: (u32, u32), ground: Color) -> Color {
    let Some(color) = canvas.pixel(at.0, at.1) else {
        return ground;
    };
    // The canvas says its pixels premultiplied, as it keeps them.
    let mut pixel = [ground.red, ground.green, ground.blue, 255];
    over(&mut pixel, &[color.red, color.green, color.blue, color.alpha]);
    Color::rgb(u32::from_be_bytes([0, pixel[0], pixel[1], pixel[2]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(frame: &Frame, x: usize, y: usize) -> [u8; 4] {
        let at = (y * frame.width + x) * 4;
        frame.rgba[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn a_canvas_is_put_over_the_ground_where_it_is_not_opaque() {
        let mut frame = Frame::new(4, 3);
        let mut canvas = Canvas::new(2, 2);
        canvas.clear(Color::TRANSPARENT);
        frame.put(&canvas, (1.0, 1.0), Color::rgb(0x10_20_30));
        assert_eq!(pixel(&frame, 1, 1), [0x10, 0x20, 0x30, 255], "the ground");
        assert_eq!(pixel(&frame, 0, 0), [0, 0, 0, 255], "outside it, untouched");
        canvas.clear(Color::rgb(0xFF_00_00));
        frame.put(&canvas, (3.0, 2.0), Color::WHITE);
        assert_eq!(pixel(&frame, 3, 2), [255, 0, 0, 255], "cut at the frame's edge");
    }

    #[test]
    fn a_half_clear_pixel_mixes_with_what_is_under_it() {
        let mut frame = Frame::new(1, 1);
        frame.fill(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        let mut canvas = Canvas::new(1, 1);
        canvas.clear(Color::BLACK.with_alpha(128));
        frame.lay(&canvas, (0.0, 0.0));
        assert_eq!(pixel(&frame, 0, 0), [127, 127, 127, 255]);
        assert_eq!(shown_at(&canvas, (0, 0), Color::WHITE), Color::rgb(0x7F_7F_7F));
    }

    #[test]
    fn a_print_tells_bytes_apart_and_the_same_bytes_alike() {
        let bytes: Vec<u8> = (0..4099_u32).map(|n| (n * 7 % 256) as u8).collect();
        let mut other = bytes.clone();
        other[4097] ^= 1;
        assert_eq!(print(&bytes), print(&bytes.clone()));
        assert_ne!(print(&bytes), print(&other), "a bit in the last few bytes");
        other[4097] ^= 1;
        other[8] ^= 0x80;
        assert_ne!(print(&bytes), print(&other));
    }

    #[test]
    fn a_canvas_partly_off_the_frame_is_cut_at_its_edges() {
        let mut frame = Frame::new(3, 3);
        let mut canvas = Canvas::new(3, 3);
        canvas.clear(Color::WHITE);
        frame.lay(&canvas, (-2.0, -2.0));
        assert_eq!(pixel(&frame, 0, 0), [255, 255, 255, 255]);
        assert_eq!(pixel(&frame, 1, 1), [0, 0, 0, 255]);
        assert_eq!(frame.row(2).len(), frame.width() * 4, "three rows");
    }
}
