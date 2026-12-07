//! The browser's bar: the tabs, the buttons and the address, a page of
//! Bek's own engine written in `ui/chrome.html` and `ui/chrome.css`, as an
//! app's page is, and drawn as the phone draws one.

use page::dom::{Document, Limit, NodeId, ROOT};
use page::{Images, Viewport};
use render::{Canvas, Color, Fonts, Rect};

const MARKUP: &str = include_str!("../ui/chrome.html");
const STYLE: &str = include_str!("../ui/chrome.css");

/// How tall the bar is, in the page's pixels: a row of tabs (40) over the
/// toolbar (44), as `ui/chrome.css` lays them out.
pub const HEIGHT: f32 = 84.0;

/// Why the bar could not be built: its own files are wrong.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the bar's markup: {0}")]
    Markup(String),
    #[error("the bar {}", .0.sentence())]
    Limit(Limit),
    #[error("the bar's markup has no #{0}")]
    Missing(&'static str),
}

impl From<Limit> for Error {
    fn from(limit: Limit) -> Self {
        Error::Limit(limit)
    }
}

/// The bar, and the elements of it the browser writes into.
pub struct Chrome {
    document: Document,
    images: Images,
    title: NodeId,
    address: NodeId,
}

impl Chrome {
    /// The bar as its files describe it, showing no page yet.
    ///
    /// # Errors
    ///
    /// When its markup or stylesheet is wrong: a fault of the build, which
    /// a test catches.
    pub fn new() -> Result<Self, Error> {
        let mut document = Document::new();
        document.set_markup(ROOT, MARKUP)?.map_err(Error::Markup)?;
        document.add_stylesheet(STYLE)?;
        let find = |id: &'static str| document.element_by_id(id).ok_or(Error::Missing(id));
        let (title, address) = (find("title")?, find("address")?);
        Ok(Self { document, images: Images::default(), title, address })
    }

    /// The tab in front says `title`.
    ///
    /// # Errors
    ///
    /// When the title is too long for a document to hold.
    pub fn show_title(&mut self, title: &str) -> Result<(), Error> {
        Ok(self.document.set_text(self.title, title)?)
    }

    /// The address field shows `address`.
    ///
    /// # Errors
    ///
    /// When the address is too long for a document to hold.
    pub fn show_address(&mut self, address: &str) -> Result<(), Error> {
        Ok(self.document.set_text(self.address, address)?)
    }

    /// The bar drawn over the whole of `canvas`, in the dark theme or not.
    pub fn draw(&mut self, canvas: &mut Canvas, fonts: &mut Fonts, dark: bool) {
        let rect = Rect::new(0.0, 0.0, canvas.width() as f32, canvas.height() as f32);
        canvas.clear(Color::TRANSPARENT);
        page::draw(&mut self.document, Viewport { rect, dark }, canvas, fonts, &self.images);
    }

    /// The bar's text, an element a line: what a test reads.
    #[must_use]
    pub fn outline(&self) -> Vec<String> {
        self.document.outline()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_built_from_its_files_and_shows_what_it_is_told() {
        let mut chrome = Chrome::new().unwrap();
        chrome.show_title("Example Domain").unwrap();
        chrome.show_address("https://example.com/").unwrap();
        let outline = chrome.outline().join("\n");
        assert!(outline.contains("Example Domain"), "{outline}");
        assert!(outline.contains("https://example.com/"), "{outline}");
    }

    #[test]
    fn the_bar_is_drawn_opaque_across_its_canvas() {
        let mut chrome = Chrome::new().unwrap();
        let mut canvas = Canvas::new(800, HEIGHT as u32);
        chrome.draw(&mut canvas, &mut Fonts::new(), false);
        let alpha = |x: usize, y: usize| canvas.rgba()[(y * 800 + x) * 4 + 3];
        assert_eq!((alpha(0, 0), alpha(799, HEIGHT as usize - 1)), (255, 255));
    }
}
