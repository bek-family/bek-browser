//! The browser's window: the bar over the page, the bar following what the
//! page says it is.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use browser::address::{self, Target};
use browser::{Chrome, chrome};
use gtk::gio;
use gtk::prelude::*;
use render::Fonts;
use webkit::prelude::*;

use crate::{Error, Options, shot, surface, theme};

/// The window's first size, in GTK's pixels: a laptop's screen, less the
/// desktop's own bars.
const DEFAULT_WIDTH: i32 = 1280;
const DEFAULT_HEIGHT: i32 = 800;
/// The page shown when none was asked for.
const BLANK: &str = "about:blank";

/// A window opened on the page `options` name.
///
/// # Errors
///
/// When the bar cannot be built from its own files.
pub fn open(
    application: &gtk::Application,
    options: &Options,
    failure: Rc<Cell<bool>>,
) -> Result<(), Error> {
    let chrome = Rc::new(RefCell::new(Chrome::new()?));
    let dark = Rc::new(Cell::new(false));
    let bar = bar(Rc::clone(&chrome), Rc::clone(&dark));
    let web = webkit::WebView::new();
    web.set_vexpand(true);
    follow(&web, &chrome, &bar);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    column.append(&bar);
    column.append(&web);
    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title("bek-browser")
        .default_width(DEFAULT_WIDTH)
        .default_height(DEFAULT_HEIGHT)
        .child(&column)
        .build();
    theme::follow(options.theme, move |is_dark| {
        dark.set(is_dark);
        bar.queue_draw();
    });
    if let Some(path) = &options.shot {
        shot::when_loaded(&web, &column, path.clone(), failure);
    }
    web.load_uri(&uri(options.address.as_deref()));
    window.present();
    Ok(())
}

/// The URI an address leads to; the blank page for none.
fn uri(address: Option<&str>) -> String {
    match address.map(|text| address::resolve(text, Path::exists)) {
        None => BLANK.to_owned(),
        Some(Target::Uri(uri)) => uri,
        Some(Target::File(path)) => gio::File::for_path(path).uri().into(),
    }
}

/// The bar, as wide as the window and as high as its page says, in the
/// theme `dark` says.
fn bar(chrome: Rc<RefCell<Chrome>>, dark: Rc<Cell<bool>>) -> gtk::DrawingArea {
    let mut fonts = Fonts::new();
    let paint = move |canvas: &mut render::Canvas| {
        chrome.borrow_mut().draw(canvas, &mut fonts, dark.get());
    };
    surface::new(Some(chrome::HEIGHT as i32), Box::new(paint))
}

/// The bar shows the page's title (its address while it has none) and its
/// address, as they change.
fn follow(web: &webkit::WebView, chrome: &Rc<RefCell<Chrome>>, bar: &gtk::DrawingArea) {
    let (shown, area) = (Rc::clone(chrome), bar.clone());
    web.connect_title_notify(move |web| {
        let title = web.title().filter(|title| !title.is_empty()).or_else(|| web.uri());
        said(shown.borrow_mut().show_title(&title.unwrap_or_default()));
        area.queue_draw();
    });
    let (shown, area) = (Rc::clone(chrome), bar.clone());
    web.connect_uri_notify(move |web| {
        said(shown.borrow_mut().show_address(&web.uri().unwrap_or_default()));
        area.queue_draw();
    });
}

/// A change the bar could not show, said where a developer sees it: the
/// page goes on regardless.
fn said(result: Result<(), chrome::Error>) {
    if let Err(error) = result {
        eprintln!("bek-browser: {error}");
    }
}
