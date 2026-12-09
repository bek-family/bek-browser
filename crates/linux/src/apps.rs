//! A tab that shows an app: a surface in the window's stack that the core
//! draws, whose mouse, wheel, keys and typed text go to the core's app —
//! as an app's own window's surface does (`app_window.rs`).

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

/// What a person does to an app's surface, handed on as the core's input.
pub type Sink = Rc<dyn Fn(AppInput)>;

/// A surface made for `tab`, put in the stack.
pub fn open(shell: &Rc<Shell>, tab: TabId) {
    let area = surface::new(None);
    let told = Rc::downgrade(shell);
    surface::paint(
        &area,
        Box::new(move |canvas, scale| {
            if let Some(shell) = told.upgrade() {
                shell.core.borrow_mut().draw_app(tab, canvas, shell.dark.get(), scale);
            }
        }),
    );
    let told = Rc::downgrade(shell);
    listen(&area, &(Rc::new(move |input| send(&told, tab, input)) as Sink));
    shell.stack.add_child(&area);
    shell.apps.borrow_mut().insert(tab, area);
}

/// `area` made to take the keyboard, its mouse, wheel, keys and typed text
/// handed to `sink`: a tab's app's, or an app's own window's.
pub fn listen(area: &gtk::DrawingArea, sink: &Sink) {
    area.set_vexpand(true);
    area.set_focusable(true);
    let pointer = Rc::new(Cell::new((0.0, 0.0)));
    click(sink, area);
    motion(sink, area, &pointer);
    wheel(sink, area, &pointer);
    keys(sink, area);
}

fn send(shell: &Weak<Shell>, tab: TabId, input: AppInput) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::App { tab, input });
    }
}

fn click(sink: &Sink, area: &gtk::DrawingArea) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
    let (told, focused) = (Rc::clone(sink), area.downgrade());
    gesture.connect_pressed(move |_, _, x, y| {
        if let Some(area) = focused.upgrade() {
            area.grab_focus();
        }
        told(AppInput::Press { at: (x as f32, y as f32) });
    });
    let told = Rc::clone(sink);
    gesture.connect_released(move |_, _, x, y| {
        told(AppInput::Release { at: (x as f32, y as f32) });
    });
    area.add_controller(gesture);
}

/// The pointer over the app, kept for the wheel, which says no place.
fn motion(sink: &Sink, area: &gtk::DrawingArea, pointer: &Rc<Cell<(f32, f32)>>) {
    let controller = gtk::EventControllerMotion::new();
    let (told, kept) = (Rc::clone(sink), Rc::clone(pointer));
    controller.connect_motion(move |_, x, y| {
        kept.set((x as f32, y as f32));
        told(AppInput::Move { at: (x as f32, y as f32) });
    });
    let told = Rc::clone(sink);
    controller.connect_leave(move |_| told(AppInput::Leave));
    area.add_controller(controller);
}

/// The wheel and a touchpad's two fingers, scrolling what is under the
/// pointer.
fn wheel(sink: &Sink, area: &gtk::DrawingArea, pointer: &Rc<Cell<(f32, f32)>>) {
    let controller = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    let (told, kept) = (Rc::clone(sink), Rc::clone(pointer));
    controller.connect_scroll(move |controller, dx, dy| {
        let step = if controller.unit() == gdk::ScrollUnit::Wheel { NOTCH } else { 1.0 };
        let (dx, dy) = ((dx * step) as f32, (dy * step) as f32);
        told(AppInput::Scroll { at: kept.get(), dx, dy });
        glib::Propagation::Stop
    });
    area.add_controller(controller);
}

/// Keys and typed text, through an input method of the app's own.
fn keys(sink: &Sink, area: &gtk::DrawingArea) {
    let method = gtk::IMMulticontext::new();
    method.set_client_widget(Some(area));
    let told = Rc::clone(sink);
    method.connect_commit(move |_, text| told(AppInput::Text(text.to_owned())));
    let keys = gtk::EventControllerKey::new();
    keys.set_im_context(Some(&method));
    let told = Rc::clone(sink);
    keys.connect_key_pressed(move |_, keyval, _, _| {
        let key = match keyval {
            gdk::Key::BackSpace => Key::Backspace,
            gdk::Key::Return | gdk::Key::KP_Enter => Key::Enter,
            _ => return glib::Propagation::Proceed,
        };
        told(AppInput::Key(key));
        glib::Propagation::Stop
    });
    area.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let entered = method.clone();
    focus.connect_enter(move |_| entered.focus_in());
    focus.connect_leave(move |_| method.focus_out());
    area.add_controller(focus);
}
