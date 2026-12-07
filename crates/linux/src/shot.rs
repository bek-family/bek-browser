//! The window saved as a PNG once its page has loaded, and the browser
//! ended: what `cargo xtask shot` looks at.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib};
use webkit::prelude::*;

use crate::Error;

/// How long after the page has loaded the window is saved: its first paint
/// reaching the window.
const SETTLE: Duration = Duration::from_millis(600);
/// How long a page may take to load before the shot is given up.
const DEADLINE: Duration = Duration::from_secs(30);

/// A shot to take of `content`, into `path`.
struct Shot {
    content: gtk::Box,
    path: PathBuf,
    failure: Rc<Cell<bool>>,
    taken: Cell<bool>,
}

/// `content` saved into `path` once `web` has loaded its page; a page that
/// has not loaded by the deadline fails the run.
pub fn when_loaded(
    web: &webkit::WebView,
    content: &gtk::Box,
    path: PathBuf,
    failure: Rc<Cell<bool>>,
) {
    let shot = Rc::new(Shot { content: content.clone(), path, failure, taken: Cell::new(false) });
    let loaded = Rc::clone(&shot);
    web.connect_load_changed(move |_, event| {
        if event == webkit::LoadEvent::Finished && !loaded.taken.replace(true) {
            let shot = Rc::clone(&loaded);
            glib::timeout_add_local_once(SETTLE, move || shot.take());
        }
    });
    glib::timeout_add_local_once(DEADLINE, move || {
        if !shot.taken.replace(true) {
            eprintln!("bek-browser: the page did not load in {} s", DEADLINE.as_secs());
            shot.failure.set(true);
            shot.end();
        }
    });
}

impl Shot {
    fn take(&self) {
        if let Err(error) = save(&self.content, &self.path) {
            eprintln!("bek-browser: {error}");
            self.failure.set(true);
        }
        self.end();
    }

    fn end(&self) {
        let window = self.content.root().and_downcast::<gtk::Window>();
        if let Some(application) = window.and_then(|window| window.application()) {
            application.quit();
        }
    }
}

/// `widget` as it is shown now, written to `path` as a PNG.
fn save(widget: &impl IsA<gtk::Widget>, path: &Path) -> Result<(), Error> {
    let (width, height) = (f64::from(widget.width()), f64::from(widget.height()));
    let snapshot = gtk::Snapshot::new();
    gtk::WidgetPaintable::new(Some(widget)).snapshot(&snapshot, width, height);
    let node = snapshot.to_node().ok_or_else(|| Error::Shot("the window drew nothing".into()))?;
    let renderer = widget.native().and_then(|native| native.renderer());
    let renderer = renderer.ok_or_else(|| Error::Shot("the window has no renderer".into()))?;
    let texture: gdk::Texture = renderer.render_texture(&node, None);
    texture.save_to_png(path).map_err(|error| Error::Shot(format!("{}: {error}", path.display())))
}
