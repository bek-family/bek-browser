//! What a person does, from GTK to the core: the mouse over the bar, the
//! keys anywhere in the window (shortcuts first, before the page sees
//! them), and, while the field has the keyboard, the keys it edits with and
//! the text the input method makes.

use std::rc::Rc;

use browser::Event;
use browser::input::{Button, Modifiers, Pointer};
use gtk::prelude::*;
use gtk::{gdk, glib};

use desk::keys::{key, modifiers, shortcut_key};

use crate::shell::Shell;

/// The bar and the window made to hand what a person does to the core.
pub fn listen(shell: &Rc<Shell>) {
    click(shell);
    motion(shell);
    shortcuts(shell);
    typing(shell);
}

/// Presses and releases on the bar. A press the core does not take (the
/// strip's empty part) is denied, so that the window's handle drags the
/// window, or maximizes it on a double click.
fn click(shell: &Rc<Shell>) {
    let gesture = gtk::GestureClick::builder().button(0).build();
    let told = Rc::downgrade(shell);
    gesture.connect_pressed(move |gesture, clicks, x, y| {
        let (Some(shell), Some(button)) = (told.upgrade(), button(gesture.current_button())) else {
            return;
        };
        let clicks = u32::try_from(clicks).unwrap_or(1);
        let action = Pointer::Press { button, clicks };
        let modifiers = modifiers(gesture.current_event_state());
        let taken = shell.send(Event::Pointer { action, at: (x as f32, y as f32), modifiers });
        gesture.set_state(if taken {
            gtk::EventSequenceState::Claimed
        } else {
            gtk::EventSequenceState::Denied
        });
    });
    let told = Rc::downgrade(shell);
    gesture.connect_released(move |gesture, _, x, y| {
        let (Some(shell), Some(button)) = (told.upgrade(), button(gesture.current_button())) else {
            return;
        };
        let modifiers = modifiers(gesture.current_event_state());
        let action = Pointer::Release { button };
        shell.send(Event::Pointer { action, at: (x as f32, y as f32), modifiers });
    });
    shell.bar.add_controller(gesture);
}

/// The pointer moving over the bar, and leaving it.
fn motion(shell: &Rc<Shell>) {
    let controller = gtk::EventControllerMotion::new();
    let told = Rc::downgrade(shell);
    controller.connect_motion(move |controller, x, y| {
        if let Some(shell) = told.upgrade() {
            let modifiers = modifiers(controller.current_event_state());
            shell.send(Event::Pointer {
                action: Pointer::Move,
                at: (x as f32, y as f32),
                modifiers,
            });
        }
    });
    let told = Rc::downgrade(shell);
    controller.connect_leave(move |_| {
        if let Some(shell) = told.upgrade() {
            let modifiers = Modifiers::NONE;
            shell.send(Event::Pointer { action: Pointer::Leave, at: (0.0, 0.0), modifiers });
        }
    });
    shell.bar.add_controller(controller);
}

/// Keys anywhere in the window, seen before the page or the field: the
/// core takes its shortcuts.
fn shortcuts(shell: &Rc<Shell>) {
    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let told = Rc::downgrade(shell);
    controller.connect_key_pressed(move |controller, keyval, keycode, state| {
        let modifiers = modifiers(state);
        let key = shortcut_key(controller, keyval, keycode, modifiers);
        let taken = match (told.upgrade(), key) {
            (Some(shell), Some(key)) => shell.send(Event::Shortcut { key, modifiers }),
            _ => false,
        };
        if taken { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    shell.window.add_controller(controller);
}

/// The field's keys and text, while the bar has the keyboard: the input
/// method first (it makes letters of keys, in any layout), the editing
/// keys it leaves after.
fn typing(shell: &Rc<Shell>) {
    let method = shell.method.clone();
    method.set_client_widget(Some(&shell.bar));
    let told = Rc::downgrade(shell);
    method.connect_commit(move |_, text| {
        if let Some(shell) = told.upgrade() {
            shell.send(Event::Text(text.to_owned()));
        }
    });
    let told = Rc::downgrade(shell);
    method.connect_preedit_changed(move |method| {
        if let Some(shell) = told.upgrade() {
            let (text, _, _) = method.preedit_string();
            shell.send(Event::Preedit(text.into()));
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_im_context(Some(&method));
    let told = Rc::downgrade(shell);
    keys.connect_key_pressed(move |_, keyval, _, state| {
        let taken = match (told.upgrade(), key(keyval)) {
            (Some(shell), Some(key)) => shell.send(Event::Key { key, modifiers: modifiers(state) }),
            _ => false,
        };
        if taken { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    shell.bar.add_controller(keys);
    focus(shell, method);
}

/// The input method told when the bar gains and loses the keyboard; the
/// core told when it loses it.
fn focus(shell: &Rc<Shell>, method: gtk::IMMulticontext) {
    let controller = gtk::EventControllerFocus::new();
    let entered = method.clone();
    controller.connect_enter(move |_| entered.focus_in());
    let told = Rc::downgrade(shell);
    controller.connect_leave(move |_| {
        method.focus_out();
        if let Some(shell) = told.upgrade() {
            shell.send(Event::Blurred);
        }
    });
    shell.bar.add_controller(controller);
}

fn button(number: u32) -> Option<Button> {
    match number {
        gdk::BUTTON_PRIMARY => Some(Button::Primary),
        gdk::BUTTON_MIDDLE => Some(Button::Middle),
        gdk::BUTTON_SECONDARY => Some(Button::Secondary),
        _ => None,
    }
}
