//! `bek-browser [address] [--shot out.png] [--theme system|light|dark]`:
//! the browser, opened on the address; with `--shot`, its window saved as
//! a PNG once the page has loaded, and the browser ended.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let options = match options(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!(
                "bek-browser: {error}\nusage: bek-browser [address] [--shot out.png] [--theme system|light|dark]"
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
            "--theme" => {
                let name = arguments.next().ok_or("--theme is system, light or dark")?;
                options.theme = linux::Theme::named(&name).ok_or(format!("no theme {name}"))?;
            }
            flag if flag.starts_with("--") => return Err(format!("no option {flag}")),
            _ if options.address.is_some() => return Err("one address at a time".into()),
            _ => options.address = Some(argument),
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
    fn an_address_a_shot_and_a_theme_are_read_in_any_order() {
        let options = parsed(&["--theme", "dark", "example.com", "--shot", "out.png"]).unwrap();
        assert_eq!(options.address.as_deref(), Some("example.com"));
        assert_eq!(options.shot, Some(PathBuf::from("out.png")));
        assert_eq!(options.theme, linux::Theme::Dark);
    }

    #[test]
    fn a_wrong_option_is_said_not_guessed() {
        assert!(parsed(&["--shot"]).unwrap_err().contains("--shot"));
        assert!(parsed(&["--theme", "blue"]).unwrap_err().contains("blue"));
        assert!(parsed(&["a.com", "b.com"]).is_err());
        assert!(parsed(&["--zoom"]).unwrap_err().contains("--zoom"));
    }
}
