//! A text field's menu, at the second button: Cut, Copy, Paste and Select
//! all, each offered where it may be done.

use std::rc::Rc;

use browser::apps::{Ability, AppInput, FIELD_MENU};
use browser::language::Language;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::apps::{Sink, paste};

/// The menu shown at (`x`, `y`) on `area`, in `language`, those of its
/// items `offered` there to choose; what is chosen handed to `sink`.
pub fn show(
    area: &gtk::DrawingArea,
    sink: &Sink,
    (offered, language): (Vec<Ability>, Language),
    (x, y): (f64, f64),
) {
    let model = gio::Menu::new();
    let group = gio::SimpleActionGroup::new();
    for (ability, words) in FIELD_MENU {
        let name = words.to_lowercase().replace(' ', "-");
        model.append(Some(language.text(words)), Some(&format!("field.{name}")));
        let action = gio::SimpleAction::new(&name, None);
        action.set_enabled(offered.contains(&ability));
        let (told, surface) = (Rc::clone(sink), area.downgrade());
        action.connect_activate(move |_, _| match ability {
            Ability::Cut => told(AppInput::Cut),
            Ability::Copy => told(AppInput::Copy),
            Ability::SelectAll => told(AppInput::SelectAll),
            Ability::Paste => {
                if let Some(area) = surface.upgrade() {
                    paste(&area, &told);
                }
            }
        });
        group.add_action(&action);
    }
    area.insert_action_group("field", Some(&group));
    let menu = gtk::PopoverMenu::from_model(Some(&model));
    menu.set_parent(area);
    menu.set_has_arrow(false);
    menu.set_halign(gtk::Align::Start);
    menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    let surface = area.downgrade();
    menu.connect_closed(move |menu| {
        // Taken down once the chosen item has acted, which it does after
        // the menu closes.
        let (menu, surface) = (menu.clone(), surface.clone());
        glib::idle_add_local_once(move || {
            menu.unparent();
            if let Some(area) = surface.upgrade() {
                area.grab_focus();
            }
        });
    });
    menu.popup();
}
