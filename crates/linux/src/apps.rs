//! A tab that shows an app: a surface in the window's stack that the core
//! draws, whose mouse, wheel, keys and typed text go to the core's app —
//! as an app's own window's surface does (`app_window.rs`).

use std::cell::Cell;
use std::rc::{Rc, Weak};

use browser::Event;
use browser::apps::{Ability, AppInput};
use browser::input::{Key, Modifiers};
use browser::language::Language;
use browser::tabs::TabId;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::shell::Shell;
use crate::{field_menu, input, surface};

/// How far a notch of the wheel scrolls, in pixels: three lines of text.
const NOTCH: f64 = 48.0;

/// What a person does to an app's surface, handed on as the core's input.
pub type Sink = Rc<dyn Fn(AppInput)>;

/// What a surface asks its core about the app's text fields.
pub struct Fields {
    /// What the menu of the field in focus may offer, and the language it
    /// speaks; none, with no text field in focus.
    pub menu: Box<dyn Fn() -> Option<(Vec<Ability>, Language)>>,
    /// Whether the pointer is over a text field.
    pub over_text: Box<dyn Fn() -> bool>,
}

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
    let sink: Sink = Rc::new(move |input| send(&told, tab, input));
    listen(&area, &sink, &Rc::new(fields(shell, tab)));
    shell.stack.add_child(&area);
    shell.apps.borrow_mut().insert(tab, area);
}

/// What `tab`'s surface asks the window's core about its app's fields.
fn fields(shell: &Rc<Shell>, tab: TabId) -> Fields {
    let (told, asked) = (Rc::downgrade(shell), Rc::downgrade(shell));
    Fields {
        menu: Box::new(move || {
            let shell = told.upgrade()?;
            let mut core = shell.core.try_borrow_mut().ok()?;
            let language = core.language();
            core.app_abilities(tab).map(|abilities| (abilities, language))
        }),
        over_text: Box::new(move || {
            let Some(shell) = asked.upgrade() else {
                return false;
            };
            shell.core.try_borrow_mut().is_ok_and(|mut core| core.app_over_text(tab))
        }),
    }
}

/// `area` made to take the keyboard, its mouse, wheel, keys and typed text
/// handed to `sink`: a tab's app's, or an app's own window's. `fields`
/// answers for its text fields.
pub fn listen(area: &gtk::DrawingArea, sink: &Sink, fields: &Rc<Fields>) {
    area.set_vexpand(true);
    area.set_focusable(true);
    let pointer = Rc::new(Cell::new((0.0, 0.0)));
    click(sink, area);
    menu(sink, area, fields);
    motion(sink, area, &pointer, fields);
    wheel(sink, area, &pointer);
    keys(sink, area, fields);
    activity(sink, area);
}

/// The page told when its window stops being the one typed in, and when
/// it is again: a caret shows only in the window in front, as GTK's does.
fn activity(sink: &Sink, area: &gtk::DrawingArea) {
    let (told, watched) = (Rc::clone(sink), Cell::new(false));
    area.connect_realize(move |area| {
        let window = area.root().and_then(|root| root.downcast::<gtk::Window>().ok());
        let Some(window) = window.filter(|_| !watched.replace(true)) else {
            return;
        };
        let (told, surface) = (Rc::clone(&told), area.downgrade());
        window.connect_is_active_notify(move |window| {
            let focused = surface.upgrade().is_some_and(|area| area.has_focus());
            told(AppInput::Focus(window.is_active() && focused));
        });
    });
}

fn send(shell: &Weak<Shell>, tab: TabId, input: AppInput) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::App { tab, input });
    }
}

/// The first button: pressed, the `n`th press in a row, Shift held or
/// not; let go.
fn click(sink: &Sink, area: &gtk::DrawingArea) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_PRIMARY).build();
    let (told, focused) = (Rc::clone(sink), area.downgrade());
    gesture.connect_pressed(move |gesture, count, x, y| {
        if let Some(area) = focused.upgrade() {
            area.grab_focus();
        }
        let shift = gesture.current_event_state().contains(gdk::ModifierType::SHIFT_MASK);
        let count = u32::try_from(count).unwrap_or(1);
        told(AppInput::Press { at: (x as f32, y as f32), count, shift });
    });
    let told = Rc::clone(sink);
    gesture.connect_released(move |_, _, x, y| {
        told(AppInput::Release { at: (x as f32, y as f32) });
    });
    area.add_controller(gesture);
}

/// The second button over a text field: its menu.
fn menu(sink: &Sink, area: &gtk::DrawingArea, fields: &Rc<Fields>) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
    let (told, surface, asked) = (Rc::clone(sink), area.downgrade(), Rc::clone(fields));
    gesture.connect_pressed(move |_, _, x, y| {
        let Some(area) = surface.upgrade() else {
            return;
        };
        area.grab_focus();
        told(AppInput::Menu { at: (x as f32, y as f32) });
        if let Some(offered) = (asked.menu)() {
            field_menu::show(&area, &told, offered, (x, y));
        }
    });
    area.add_controller(gesture);
}

/// The pointer over the app, kept for the wheel, which says no place; an
/// I-beam over a text field.
fn motion(
    sink: &Sink,
    area: &gtk::DrawingArea,
    pointer: &Rc<Cell<(f32, f32)>>,
    fields: &Rc<Fields>,
) {
    let controller = gtk::EventControllerMotion::new();
    let (told, kept, asked) = (Rc::clone(sink), Rc::clone(pointer), Rc::clone(fields));
    let (surface, beam) = (area.downgrade(), Cell::new(false));
    controller.connect_motion(move |_, x, y| {
        kept.set((x as f32, y as f32));
        told(AppInput::Move { at: (x as f32, y as f32) });
        let over = (asked.over_text)();
        if over != beam.replace(over)
            && let Some(area) = surface.upgrade()
        {
            area.set_cursor_from_name(over.then_some("text"));
        }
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

/// Keys and typed text, through an input method of the app's own; with a
/// text field in focus, its keys: the arrows, Home and End, Backspace and
/// Delete, Enter, and copying, cutting and pasting. Other keys, and all
/// with no field in focus, are the window's.
fn keys(sink: &Sink, area: &gtk::DrawingArea, fields: &Rc<Fields>) {
    let method = gtk::IMMulticontext::new();
    method.set_client_widget(Some(area));
    let told = Rc::clone(sink);
    method.connect_commit(move |_, text| told(AppInput::Text(text.to_owned())));
    let keys = gtk::EventControllerKey::new();
    keys.set_im_context(Some(&method));
    let (told, surface, asked) = (Rc::clone(sink), area.downgrade(), Rc::clone(fields));
    keys.connect_key_pressed(move |controller, keyval, keycode, state| {
        if (asked.menu)().is_none() {
            return glib::Propagation::Proceed;
        }
        let modifiers = input::modifiers(state);
        let key = input::shortcut_key(controller, keyval, keycode, modifiers);
        let Some(input) = key.and_then(|key| field_key(key, modifiers)) else {
            return glib::Propagation::Proceed;
        };
        match (input, surface.upgrade()) {
            (FieldKey::Paste, Some(area)) => paste(&area, &told),
            (FieldKey::Paste, None) => {}
            (FieldKey::Input(input), _) => told(input),
        }
        glib::Propagation::Stop
    });
    area.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let (entered, told) = (method.clone(), Rc::clone(sink));
    focus.connect_enter(move |_| {
        entered.focus_in();
        told(AppInput::Focus(true));
    });
    let told = Rc::clone(sink);
    focus.connect_leave(move |_| {
        method.focus_out();
        told(AppInput::Focus(false));
    });
    area.add_controller(focus);
}

/// What a key does to the text field in focus.
enum FieldKey {
    Input(AppInput),
    /// The clipboard's text, read first.
    Paste,
}

/// What `key` with `modifiers` does to the text field in focus; none for
/// a key that is not its.
fn field_key(key: Key, modifiers: Modifiers) -> Option<FieldKey> {
    let input = match (key, modifiers.control, modifiers.shift) {
        (Key::Character('v'), true, _) | (Key::Insert, _, true) => return Some(FieldKey::Paste),
        (Key::Character('c'), true, _) | (Key::Insert, true, false) => AppInput::Copy,
        (Key::Character('x'), true, _) | (Key::Delete, false, true) => AppInput::Cut,
        (Key::Character('a'), true, _) => AppInput::SelectAll,
        (
            Key::Left
            | Key::Right
            | Key::Up
            | Key::Down
            | Key::Home
            | Key::End
            | Key::Backspace
            | Key::Delete
            | Key::Enter,
            _,
            _,
        ) => AppInput::Key(key, modifiers),
        _ => return None,
    };
    Some(FieldKey::Input(input))
}

/// The clipboard's text pasted in the text field in focus, once read.
pub fn paste(area: &gtk::DrawingArea, sink: &Sink) {
    let told = Rc::clone(sink);
    area.clipboard().read_text_async(None::<&gio::Cancellable>, move |text| {
        if let Ok(Some(text)) = text {
            told(AppInput::Paste(text.to_string()));
        }
    });
}
