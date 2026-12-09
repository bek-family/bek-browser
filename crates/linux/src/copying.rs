//! What apps copy, put on the desktop's clipboard; a secret (a password)
//! taken off it again after half a minute, unless something else was
//! copied since — by this program, or by another.

use std::cell::Cell;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib};

/// How long a secret stays on the clipboard.
const SECRET: Duration = Duration::from_secs(30);

thread_local! {
    /// How many copies were made: a secret's clearing gives way to a
    /// later copy.
    static COPIES: Cell<u64> = const { Cell::new(0) };
}

/// `text` put on `widget`'s clipboard; taken off again after a while when
/// it is a `secret`.
pub fn copy(widget: &impl IsA<gtk::Widget>, text: &str, secret: bool) {
    let clipboard = widget.as_ref().clipboard();
    clipboard.set_text(text);
    let copy = COPIES.get() + 1;
    COPIES.set(copy);
    if secret {
        glib::timeout_add_local_once(SECRET, move || forget(&clipboard, copy));
    }
}

/// The secret of copy `copy` taken off `clipboard`, if it is still the
/// last copied, here and anywhere.
fn forget(clipboard: &gdk::Clipboard, copy: u64) {
    if COPIES.get() == copy && clipboard.is_local() {
        let _ = clipboard.set_content(None::<&gdk::ContentProvider>);
    }
}
