//! A tab that shows an app: a surface in the window's stack that the core
//! draws, whose mouse, wheel, keys and typed text go to the core's app —
//! as an app's own window's surface does (`desk`'s `app_window`).

use std::rc::{Rc, Weak};

use browser::Event;
use browser::apps::AppInput;
use browser::tabs::TabId;
use desk::page::{Fields, Sink, listen};
use desk::surface;

use crate::shell::Shell;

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

fn send(shell: &Weak<Shell>, tab: TabId, input: AppInput) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::App { tab, input });
    }
}
