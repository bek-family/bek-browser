//! `bek-browser [address…] [--private] [--theme system|light|dark]
//! [--shot out.png] [--shots folder]`: the browser, a tab for each
//! address; with `--private`, in a private window. A browser already
//! running opens them instead, in its window. With `--shot`, its window
//! saved as a PNG once the pages have loaded, and the browser ended; with
//! `--shots`, saved into the folder each time SIGUSR1 comes. With
//! `--app`, an app (an installed app's name, or an app's address) in a
//! window of its own, as its entry among the desktop's apps opens it.

use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match linux::Options::parse(arguments.clone()) {
        Ok(options) if options.app.is_some() => {
            if linux::run_app(&options) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Ok(options) if linux::run(&arguments, options.alone()) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("bek-browser: {error}\n{}", linux::USAGE);
            ExitCode::FAILURE
        }
    }
}
