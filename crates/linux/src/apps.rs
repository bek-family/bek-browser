//! A tab that shows an app: a surface in the window's stack that the core
//! draws, whose mouse, wheel, keys and typed text go to the core's app.

use std::cell::Cell;
use std::rc::{Rc, Weak};

use browser::Event;
use browser::apps::AppInput;
use browser::input::Key;
use browser::tabs::TabId;
use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::shell::Shell;
use crate::surface;

/// How far a notch of the wheel scrolls, in pixels: three lines of text.
const NOTCH: f64 = 48.0;

/// A surface made for `tab`, put in the stack.
pub fn open(shell: &Rc<Shell>, tab: TabId) {
    let area = surface::new(None);
    area.set_vexpand(true);
    area.set_focusable(true);
    let told = Rc::downgrade(shell);
    surface::paint(
        &area,
        Box::new(move |canvas, scale| {
            if let Some(shell) = told.upgrade() {
                shell.core.borrow_mut().draw_app(tab, canvas, shell.dark.get(), scale);
            }
        }),
    );
    let pointer = Rc::new(Cell::new((0.0, 0.0)));
    click(shell, tab, &area);
    motion(shell, tab, &area, &pointer);
    wheel(shell, tab, &area, &pointer);
    keys(shell, tab, &area);
    shell.stack.add_child(&area);
    shell.apps.borrow_mut().insert(tab, area);
}

fn send(shell: &Weak<Shell>, tab: TabId, input: AppInput) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::App { tab, input });
    }
}

fn click(shell: &Rc<Shell>, tab: TabId, area: &gtk::DrawingArea) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
    let told = Rc::downgrade(shell);
    let focused = area.downgrade();
    gesture.connect_pressed(move |_, _, x, y| {
        if let Some(area) = focused.upgrade() {
            area.grab_focus();
        }
        send(&told, tab, AppInput::Press { at: (x as f32, y as f32) });
    });
    let told = Rc::downgrade(shell);
    gesture.connect_released(move |_, _, x, y| {
        send(&told, tab, AppInput::Release { at: (x as f32, y as f32) });
    });
    area.add_controller(gesture);
}

/// The pointer over the app, kept for the wheel, which says no place.
fn motion(shell: &Rc<Shell>, tab: TabId, area: &gtk::DrawingArea, pointer: &Rc<Cell<(f32, f32)>>) {
    let controller = gtk::EventControllerMotion::new();
    let (told, kept) = (Rc::downgrade(shell), Rc::clone(pointer));
    controller.connect_motion(move |_, x, y| {
        kept.set((x as f32, y as f32));
        send(&told, tab, AppInput::Move { at: (x as f32, y as f32) });
    });
    let told = Rc::downgrade(shell);
    controller.connect_leave(move |_| send(&told, tab, AppInput::Leave));
    area.add_controller(controller);
}

/// The wheel and a touchpad's two fingers, scrolling what is under the
/// pointer.
fn wheel(shell: &Rc<Shell>, tab: TabId, area: &gtk::DrawingArea, pointer: &Rc<Cell<(f32, f32)>>) {
    let controller = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    let (told, kept) = (Rc::downgrade(shell), Rc::clone(pointer));
    controller.connect_scroll(move |controller, dx, dy| {
        let step = if controller.unit() == gdk::ScrollUnit::Wheel { NOTCH } else { 1.0 };
        let (dx, dy) = ((dx * step) as f32, (dy * step) as f32);
        send(&told, tab, AppInput::Scroll { at: kept.get(), dx, dy });
        glib::Propagation::Stop
    });
    area.add_controller(controller);
}

/// Keys and typed text, through an input method of the app's own.
fn keys(shell: &Rc<Shell>, tab: TabId, area: &gtk::DrawingArea) {
    let method = gtk::IMMulticontext::new();
    method.set_client_widget(Some(area));
    let told = Rc::downgrade(shell);
    method.connect_commit(move |_, text| send(&told, tab, AppInput::Text(text.to_owned())));
    let keys = gtk::EventControllerKey::new();
    keys.set_im_context(Some(&method));
    let told = Rc::downgrade(shell);
    keys.connect_key_pressed(move |_, keyval, _, _| {
        let key = match keyval {
            gdk::Key::BackSpace => Key::Backspace,
            gdk::Key::Return | gdk::Key::KP_Enter => Key::Enter,
            _ => return glib::Propagation::Proceed,
        };
        send(&told, tab, AppInput::Key(key));
        glib::Propagation::Stop
    });
    area.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let entered = method.clone();
    focus.connect_enter(move |_| entered.focus_in());
    focus.connect_leave(move |_| method.focus_out());
    area.add_controller(focus);
}
