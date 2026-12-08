//! `bek-browser [address…] [--private] [--theme system|light|dark]
//! [--shot out.png] [--shots folder]`: the browser, a tab for each
//! address; with `--private`, in a private window. A browser already
//! running opens them instead, in its window. With `--shot`, its window
//! saved as a PNG once the pages have loaded, and the browser ended; with
//! `--shots`, saved into the folder each time SIGUSR1 comes.

use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match linux::Options::parse(arguments.clone()) {
        Ok(options) if linux::run(&arguments, options.alone()) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("bek-browser: {error}\n{}", linux::USAGE);
            ExitCode::FAILURE
        }
    }
}
