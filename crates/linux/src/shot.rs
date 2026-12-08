//! The window saved as a PNG: once every page has loaded, the browser then
//! ended (`--shot`, what `cargo xtask shot` looks at), or each time the
//! browser is sent SIGUSR1 (`--shots`, what `cargo xtask try` looks at
//! between the steps it takes).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};
use webkit::prelude::*;

use crate::Error;

/// How long after the last page has loaded the window is saved: its first
/// paint reaching the window.
const SETTLE: Duration = Duration::from_millis(600);
/// How long the pages may take to load before the shot is given up.
const DEADLINE: Duration = Duration::from_secs(30);
/// The signal that asks for a shot: Linux's SIGUSR1.
const SIGUSR1: i32 = 10;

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
        let saved = window.ok_or_else(|| Error::Shot("no window to save".into()));
        if let Err(error) = saved.and_then(|window| save(&window, &self.path)) {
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

/// `window` saved into `folder` as `1.png`, `2.png`… each time the browser
/// is sent SIGUSR1; each written whole under another name first, so that
/// a file that is there is complete.
pub fn on_signal(window: &gtk::ApplicationWindow, folder: PathBuf) {
    tell_origin(window, folder.join("origin"));
    let window = window.downgrade();
    let count = Cell::new(0);
    glib_unix::unix_signal_add_local(SIGUSR1, move || {
        let Some(window) = window.upgrade() else {
            return glib::ControlFlow::Break;
        };
        count.set(count.get() + 1);
        let (part, path) = (folder.join("next.part"), folder.join(format!("{}.png", count.get())));
        let saved = save(window.upcast_ref(), &part).and_then(|()| {
            std::fs::rename(&part, &path).map_err(|error| Error::Shot(error.to_string()))
        });
        if let Err(error) = saved {
            eprintln!("bek-browser: {error}");
        }
        glib::ControlFlow::Continue
    });
}

/// Where the bar's top left is in `window`'s surface, written to `path`
/// once the window is first drawn: what `cargo xtask try` adds to the
/// places it clicks, which it reads off the shots.
fn tell_origin(window: &gtk::ApplicationWindow, path: PathBuf) {
    let told = Cell::new(false);
    window.add_tick_callback(move |window, _| {
        if let Some((x, y)) = origin(window.upcast_ref()).filter(|_| !told.replace(true))
            && let Err(error) = std::fs::write(&path, format!("{x} {y}"))
        {
            eprintln!("bek-browser: {}: {error}", path.display());
        }
        if told.get() { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
    });
}

/// `window`'s bar and page as they are shown now, written to `path` as a
/// PNG: what the window shows, without the shadow and the frame the
/// desktop gives it. Shots are for X (Xvfb, where `cargo xtask` takes
/// them): on GNOME's Wayland a widget's snapshot comes out empty.
fn save(window: &gtk::Window, path: &Path) -> Result<(), Error> {
    let origin = origin(window).ok_or_else(|| Error::Shot("the window shows nothing".into()))?;
    let snapshot = gtk::Snapshot::new();
    // As many pixels as the screen shows it with: twice as many on a
    // high-density screen.
    let scale = window.surface().map_or(1.0, |surface| surface.scale()) as f32;
    snapshot.scale(scale, scale);
    for part in [window.titlebar(), window.child()].into_iter().flatten() {
        if let Some(at) = part.compute_point(window, &graphene::Point::zero()) {
            draw_at(&snapshot, &part, (at.x() - origin.0, at.y() - origin.1));
        }
    }
    for popover in popovers(window.upcast_ref()) {
        if let (Some(at), Some(child)) = (popover_place(window, &popover, origin), popover.child())
        {
            draw_at(&snapshot, &child, at);
        }
    }
    let node = snapshot.to_node().ok_or_else(|| Error::Shot("the window drew nothing".into()))?;
    let renderer =
        window.renderer().ok_or_else(|| Error::Shot("the window has no renderer".into()))?;
    let texture: gdk::Texture = renderer.render_texture(&node, None);
    texture.save_to_png(path).map_err(|error| Error::Shot(format!("{}: {error}", path.display())))
}

/// `widget` drawn into `snapshot` with its top left at `at`.
fn draw_at(snapshot: &gtk::Snapshot, widget: &gtk::Widget, at: (f32, f32)) {
    let (width, height) = (f64::from(widget.width()), f64::from(widget.height()));
    snapshot.save();
    snapshot.translate(&graphene::Point::new(at.0, at.1));
    gtk::WidgetPaintable::new(Some(widget)).snapshot(snapshot, width, height);
    snapshot.restore();
}

/// The popovers open under `widget`: surfaces of their own, which a
/// shot puts where the desktop shows them.
fn popovers(widget: &gtk::Widget) -> Vec<gtk::Popover> {
    let mut found = Vec::new();
    let mut child = widget.first_child();
    while let Some(next) = child {
        match next.downcast_ref::<gtk::Popover>() {
            Some(popover) if popover.is_visible() => found.push(popover.clone()),
            Some(_) => {}
            None => found.extend(popovers(&next)),
        }
        child = next.next_sibling();
    }
    found
}

/// Where `popover`'s child is in a shot of `window` whose bar starts at
/// `origin`: the popup's place on the window's surface, past each
/// surface's own margins.
fn popover_place(
    window: &gtk::Window,
    popover: &gtk::Popover,
    origin: (f32, f32),
) -> Option<(f32, f32)> {
    let popup = popover.surface()?.downcast::<gdk::Popup>().ok()?;
    let child = popover.child()?;
    let inside = child.compute_point(popover, &graphene::Point::zero())?;
    let (popover_x, popover_y) = popover.surface_transform();
    let (window_x, window_y) = window.surface_transform();
    let x = f64::from(popup.position_x()) + popover_x - window_x + f64::from(inside.x());
    let y = f64::from(popup.position_y()) + popover_y - window_y + f64::from(inside.y());
    Some((x as f32 - origin.0, y as f32 - origin.1))
}

/// Where the bar's top left is in the window's surface: past the frame and
/// the shadow the desktop gives it.
fn origin(window: &gtk::Window) -> Option<(f32, f32)> {
    let bar = window.titlebar().or_else(|| window.child())?;
    let at = bar.compute_point(window, &graphene::Point::zero())?;
    Some((at.x(), at.y()))
}
