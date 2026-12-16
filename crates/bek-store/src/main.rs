//! `bek-store [--app name|address] [--theme system|light|dark]
//! [--shots folder]`: Bek apps' store in a window of its own, apart from
//! any browser; with `--app`, an app (an installed app's name, or an app's
//! address) in its window instead, as its entry among the desktop's apps
//! opens it. With `--shots`, the window saved into the folder each time
//! SIGUSR1 comes.

mod options;
mod outside;

use std::process::ExitCode;

use browser::app_window::{AppWindow, Place};
use desk::app_window::{Bar, Frame, run};

use crate::options::{Options, USAGE};

/// The store's name on the desktop and on the session bus.
const ID: &str = "io.github.bek_family.Store";
const TITLE: &str = "Bek Store";
/// The store's window's first size, in GTK's pixels: its wide layout, on a
/// laptop's screen; and its smallest, a phone's.
const SIZE: (i32, i32) = (1120, 780);
const SMALLEST: (i32, i32) = (360, 480);

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("bek-store: {error}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let ended = match options.app.clone() {
        Some(target) => {
            let frame = Frame { shots: options.shots, ..Frame::of_app(&target, options.theme) };
            run(frame, move |waker| AppWindow::open(&target, waker), outside::open)
        }
        None => run(store(options), |waker| AppWindow::store(Place::Desktop, waker), outside::open),
    };
    if ended { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The store's window, as `options` say.
fn store(options: Options) -> Frame {
    Frame {
        id: ID.to_owned(),
        bar: Bar::Titled(TITLE.to_owned()),
        size: SIZE,
        smallest: SMALLEST,
        theme: options.theme,
        shots: options.shots,
    }
}
