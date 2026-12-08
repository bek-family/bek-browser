//! `bek-browser [address…] [--private] [--theme system|light|dark]
//! [--shot out.png] [--shots folder]`: the browser, a tab for each
//! address; with `--private`, in a private window. With `--shot`,
//! its window saved as a PNG once the pages have loaded, and the browser
//! ended; with `--shots`, saved into the folder each time SIGUSR1 comes.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let options = match options(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!(
                "bek-browser: {error}\nusage: bek-browser [address…] [--private] [--theme system|light|dark] [--shot out.png] [--shots folder]"
            );
            return ExitCode::FAILURE;
        }
    };
    if linux::run(options) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The options the arguments give.
fn options(mut arguments: impl Iterator<Item = String>) -> Result<linux::Options, String> {
    let mut options = linux::Options::default();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--shot" => {
                let path = arguments.next().ok_or("--shot names the PNG to save")?;
                options.shot = Some(PathBuf::from(path));
            }
            "--shots" => {
                let folder = arguments.next().ok_or("--shots names the folder to save into")?;
                options.shots = Some(PathBuf::from(folder));
            }
            "--private" => options.private = true,
            "--theme" => {
                let name = arguments.next().ok_or("--theme is system, light or dark")?;
                options.theme = linux::Theme::named(&name).ok_or(format!("no theme {name}"))?;
            }
            flag if flag.starts_with("--") => return Err(format!("no option {flag}")),
            _ => options.addresses.push(argument),
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<linux::Options, String> {
        options(arguments.iter().map(ToString::to_string))
    }

    #[test]
    fn addresses_a_shot_and_a_theme_are_read_in_any_order() {
        let options =
            parsed(&["--theme", "dark", "a.com", "--shot", "out.png", "b.com", "--private"])
                .unwrap();
        assert_eq!(options.addresses, ["a.com", "b.com"]);
        assert!(options.private);
        assert_eq!(options.shot, Some(PathBuf::from("out.png")));
        assert_eq!(options.theme, linux::Theme::Dark);
    }

    #[test]
    fn a_wrong_option_is_said_not_guessed() {
        assert!(parsed(&["--shot"]).unwrap_err().contains("--shot"));
        assert!(parsed(&["--theme", "blue"]).unwrap_err().contains("blue"));
        assert!(parsed(&["--zoom"]).unwrap_err().contains("--zoom"));
    }
}
