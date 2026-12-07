//! A widget showing what Bek's engine draws: a `DrawingArea` whose
//! pixels come from a `render::Canvas`, made again when its size changes.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::cairo;
use gtk::prelude::*;
use render::Canvas;

/// What draws a surface's canvas, at the canvas's own size.
pub type Paint = Box<dyn FnMut(&mut Canvas)>;

/// A widget `height` pixels high, or as high as it is given for `None`.
pub fn new(height: Option<i32>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().hexpand(true).build();
    if let Some(height) = height {
        area.set_content_height(height);
    }
    area
}

/// `area` drawn by `paint` from now on.
pub fn paint(area: &gtk::DrawingArea, paint: Paint) {
    let paint = Rc::new(RefCell::new(paint));
    let canvas: RefCell<Option<Canvas>> = RefCell::new(None);
    area.set_draw_func(move |_, context, width, height| {
        if width <= 0 || height <= 0 {
            return;
        }
        let mut kept = canvas.borrow_mut();
        let canvas = sized(&mut kept, width as u32, height as u32);
        (paint.borrow_mut())(canvas);
        if let Err(error) = show(context, canvas) {
            eprintln!("bek-browser: a surface was not shown: {error}");
        }
    });
}

/// The canvas kept, made again when it is not `width` by `height`.
fn sized(kept: &mut Option<Canvas>, width: u32, height: u32) -> &mut Canvas {
    let fits =
        kept.as_ref().is_some_and(|canvas| (canvas.width(), canvas.height()) == (width, height));
    if !fits {
        *kept = Some(Canvas::new(width, height));
    }
    kept.as_mut().expect("a canvas was just kept")
}

/// The canvas painted where `context` draws.
fn show(context: &cairo::Context, canvas: &Canvas) -> Result<(), cairo::Error> {
    let image = image(canvas)?;
    context.set_source_surface(&image, 0.0, 0.0)?;
    context.paint()
}

/// The canvas as cairo's image: premultiplied ARGB, each pixel a 32-bit
/// word in the machine's byte order, where the canvas is RGBA bytes.
fn image(canvas: &Canvas) -> Result<cairo::ImageSurface, cairo::Error> {
    let (width, height) = (canvas.width(), canvas.height());
    let mut data = Vec::with_capacity(canvas.rgba().len());
    for &[red, green, blue, alpha] in canvas.rgba().as_chunks::<4>().0 {
        let word = u32::from_be_bytes([alpha, red, green, blue]);
        data.extend_from_slice(&word.to_ne_bytes());
    }
    let stride = width as i32 * 4;
    cairo::ImageSurface::create_for_data(
        data,
        cairo::Format::ARgb32,
        width as i32,
        height as i32,
        stride,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use render::Color;

    #[test]
    fn a_canvas_becomes_cairos_argb_words() {
        let mut canvas = Canvas::new(2, 1);
        canvas.clear(Color::rgb(0x11_22_33));
        let image = image(&canvas).unwrap();
        let mut image = image;
        let data = image.data().unwrap();
        let word = u32::from_ne_bytes([data[0], data[1], data[2], data[3]]);
        assert_eq!(word, 0xFF_11_22_33);
    }

    #[test]
    fn a_canvas_is_made_again_only_for_a_new_size() {
        let mut kept = None;
        sized(&mut kept, 4, 2).clear(Color::WHITE);
        assert_eq!(sized(&mut kept, 4, 2).rgba()[0], 255, "the same canvas, kept");
        assert_eq!(sized(&mut kept, 5, 2).width(), 5);
    }
}
