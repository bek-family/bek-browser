//! The program running, whichever it is: its name, which what it says on
//! the console begins with, and started again, as the desktop starts it.

use std::fmt::Display;
use std::path::PathBuf;

use gtk::prelude::*;
use gtk::{gio, glib};

/// The program's name: its file's, `bek-browser`.
#[must_use]
pub fn name() -> String {
    let program = std::env::current_exe().ok();
    let name = program.as_ref().and_then(|program| program.file_stem());
    name.map_or_else(|| "bek".to_owned(), |name| name.to_string_lossy().into_owned())
}

/// `what` went wrong, said on the console.
pub fn complain(what: impl Display) {
    eprintln!("{}: {what}", name());
}

/// This program started again with `arguments`, as another program starts
/// it — through the desktop, so that the window it opens comes to the
/// front.
pub fn launch(arguments: &[&str]) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let line = command_line(&program, arguments);
    let flags = gio::AppInfoCreateFlags::SUPPORTS_STARTUP_NOTIFICATION;
    let launched = gio::AppInfo::create_from_commandline(&line, None, flags).and_then(|program| {
        let context = gtk::gdk::Display::default().map(|display| display.app_launch_context());
        program.launch(&[], context.as_ref())
    });
    if let Err(error) = launched {
        complain(error);
    }
}

/// `program` run with `arguments`, as a desktop entry writes it.
fn command_line(program: &PathBuf, arguments: &[&str]) -> String {
    let mut line = glib::shell_quote(program).to_string_lossy().into_owned();
    for argument in arguments {
        line.push(' ');
        line.push_str(&glib::shell_quote(argument).to_string_lossy());
    }
    // A desktop entry's `%` begins a field code.
    line.replace('%', "%%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_line_quotes_what_it_is_given() {
        let line = command_line(&PathBuf::from("/opt/my apps/bek"), &["--app", "a%20b's"]);
        assert_eq!(line, r"'/opt/my apps/bek' '--app' 'a%%20b'\''s'");
    }
}
