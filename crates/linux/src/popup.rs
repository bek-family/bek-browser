//! The popup the bar opens — the menu, the downloads — as a GTK popover
//! hanging from the bar: a surface of its own above the page, which Bek's
//! engine draws, and whose mouse goes to the core. A click outside it or
//! Escape closes it, and the core is told.

use std::rc::Rc;

use browser::Event;
use browser::input::{Button, Pointer};
use gtk::gdk;
use gtk::prelude::*;
use render::Rect;

use crate::shell::Shell;
use crate::surface;

/// The popover's own frame taken away, so that the page draws its card;
/// its shadow kept.
const STYLE: &str = "popover.bek-popup > contents { padding: 0; background: none; border: none; \
                     border-radius: 12px; }";

/// The popover and the area it draws on, made for the bar.
pub fn new(bar: &gtk::DrawingArea) -> (gtk::Popover, gtk::DrawingArea) {
    let area = surface::new(None);
    let popover = gtk::Popover::builder()
        .child(&area)
        .has_arrow(false)
        .autohide(true)
        .position(gtk::PositionType::Bottom)
        .halign(gtk::Align::End)
        .css_classes(["bek-popup"])
        .build();
    popover.set_parent(bar);
    let provider = gtk::CssProvider::new();
    provider.load_from_string(STYLE);
    gtk::style_context_add_provider_for_display(
        &bar.display(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    (popover, area)
}

/// The popup drawn by the core and its mouse handed to the core.
pub fn listen(shell: &Rc<Shell>) {
    let told = Rc::downgrade(shell);
    surface::paint(
        &shell.popup,
        Box::new(move |canvas, scale| {
            if let Some(shell) = told.upgrade() {
                shell.core.borrow_mut().draw_popup(canvas, shell.dark.get(), scale);
            }
        }),
    );
    click(shell);
    motion(shell);
    let told = Rc::downgrade(shell);
    shell.popover.connect_closed(move |_| {
        if let Some(shell) = told.upgrade() {
            shell.send(Event::PopupClosed);
        }
    });
}

/// The popup opened below `anchor`, a place on the bar, `size` large; one
/// that `grabs` closes at a click outside it, one that does not leaves the
/// keyboard where it is.
pub fn open(shell: &Shell, anchor: Rect, size: (f32, f32), grabs: bool) {
    shell.popover.set_autohide(grabs);
    shell.popover.set_halign(if grabs { gtk::Align::End } else { gtk::Align::Start });
    resize(&shell.popup, size);
    let pointing = gdk::Rectangle::new(
        anchor.x as i32,
        anchor.y as i32,
        anchor.width.ceil() as i32,
        anchor.height.ceil() as i32,
    );
    shell.popover.set_pointing_to(Some(&pointing));
    shell.popover.popup();
    shell.popup.queue_draw();
}

/// The popup's area made `size` large.
pub fn resize(area: &gtk::DrawingArea, (width, height): (f32, f32)) {
    let (width, height) = (width.ceil() as i32, height.ceil() as i32);
    if (area.content_width(), area.content_height()) != (width, height) {
        area.set_content_width(width);
        area.set_content_height(height);
    }
}

fn click(shell: &Rc<Shell>) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
    let told = Rc::downgrade(shell);
    gesture.connect_pressed(move |_, clicks, x, y| {
        let clicks = u32::try_from(clicks).unwrap_or(1);
        let action = Pointer::Press { button: Button::Primary, clicks };
        send(&told, action, (x, y));
    });
    let told = Rc::downgrade(shell);
    gesture.connect_released(move |_, _, x, y| {
        send(&told, Pointer::Release { button: Button::Primary }, (x, y));
    });
    shell.popup.add_controller(gesture);
}

fn motion(shell: &Rc<Shell>) {
    let controller = gtk::EventControllerMotion::new();
    let told = Rc::downgrade(shell);
    controller.connect_motion(move |_, x, y| send(&told, Pointer::Move, (x, y)));
    let told = Rc::downgrade(shell);
    controller.connect_leave(move |_| send(&told, Pointer::Leave, (0.0, 0.0)));
    shell.popup.add_controller(controller);
}

fn send(shell: &std::rc::Weak<Shell>, action: Pointer, (x, y): (f64, f64)) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::PopupPointer { action, at: (x as f32, y as f32) });
    }
}
