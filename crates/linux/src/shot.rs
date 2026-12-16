//! The window saved as a PNG once every page has loaded, the browser then
//! ended (`--shot`, what `cargo xtask shot` looks at).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use webkit::prelude::*;

use crate::Error;

/// How long after the last page has loaded the window is saved: its first
/// paint reaching the window.
const SETTLE: Duration = Duration::from_millis(600);
/// How long the pages may take to load before the shot is given up.
const DEADLINE: Duration = Duration::from_secs(30);

/// A shot to take of a window, into a file, once its pages have loaded.
pub struct Shot {
    path: PathBuf,
    failure: Rc<Cell<bool>>,
    window: RefCell<Option<gtk::Window>>,
    /// The pages watched, and how many of them have loaded.
    pages: Cell<usize>,
    loaded: Cell<usize>,
    taken: Cell<bool>,
}

impl Shot {
    pub fn new(path: PathBuf, failure: Rc<Cell<bool>>) -> Rc<Self> {
        let none = || Cell::new(0);
        let window = RefCell::new(None);
        Rc::new(Self {
            path,
            failure,
            window,
            pages: none(),
            loaded: none(),
            taken: Cell::new(false),
        })
    }

    /// `window` the one to save; pages not loaded by the deadline fail
    /// the run.
    pub fn begin(self: &Rc<Self>, window: &impl IsA<gtk::Window>) {
        self.window.replace(Some(window.clone().upcast()));
        let shot = Rc::clone(self);
        glib::timeout_add_local_once(DEADLINE, move || {
            if !shot.taken.replace(true) {
                eprintln!("bek-browser: the pages did not load in {} s", DEADLINE.as_secs());
                shot.failure.set(true);
                shot.end();
            }
        });
    }

    /// `page` one of those to wait for: its first load counted once.
    pub fn watch(self: &Rc<Self>, page: &webkit::WebView) {
        self.pages.set(self.pages.get() + 1);
        let (shot, counted) = (Rc::clone(self), Cell::new(false));
        page.connect_load_changed(move |_, event| {
            if event != webkit::LoadEvent::Finished || counted.replace(true) {
                return;
            }
            shot.loaded.set(shot.loaded.get() + 1);
            if shot.loaded.get() == shot.pages.get() && !shot.taken.replace(true) {
                let shot = Rc::clone(&shot);
                glib::timeout_add_local_once(SETTLE, move || shot.take());
            }
        });
    }

    fn take(&self) {
        let window = self.window.borrow().clone();
        let saved = window.ok_or(Error::NoWindow);
        let saved = saved.and_then(|window| Ok(desk::shots::save(&window, &self.path)?));
        if let Err(error) = saved {
            eprintln!("bek-browser: {error}");
            self.failure.set(true);
        }
        self.end();
    }

    fn end(&self) {
        let window = self.window.borrow().clone();
        if let Some(application) = window.and_then(|window| window.application()) {
            application.quit();
        }
    }
}
