//! What the store is started with, read from its arguments.

use std::path::PathBuf;

use desk::Theme;

/// How the store is started.
pub const USAGE: &str =
    "usage: bek-store [--app name|address] [--theme system|light|dark] [--shots folder]";

/// What the store was started with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// An app to open in a window of its own, in place of the store: an
    /// installed app's name, or an app's address.
    pub app: Option<String>,
    /// Light or dark: as the settings say unless told.
    pub theme: Theme,
    /// Save the window into this folder each time SIGUSR1 comes.
    pub shots: Option<PathBuf>,
}

impl Options {
    /// The options `arguments` give (the program's name not among them).
    ///
    /// # Errors
    ///
    /// What is wrong with them: an option unknown, or missing its value.
    pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut arguments = arguments.into_iter();
        let mut options = Self::default();
        while let Some(argument) = arguments.next() {
            let mut value = |names: &str| arguments.next().ok_or(format!("{argument} {names}"));
            match argument.as_str() {
                "--app" => options.app = Some(value("names an app, or its address")?),
                "--theme" => {
                    let name = value("is system, light or dark")?;
                    options.theme = Theme::named(&name).ok_or(format!("no theme {name}"))?;
                }
                "--shots" => options.shots = Some(value("names the folder to save into")?.into()),
                _ => return Err(format!("no option {argument}")),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<Options, String> {
        Options::parse(arguments.iter().map(ToString::to_string))
    }

    #[test]
    fn the_store_is_opened_by_no_option_and_an_app_by_its_name() {
        assert_eq!(parsed(&[]), Ok(Options::default()));
        let options = parsed(&["--app", "notes", "--theme", "dark", "--shots", "/tmp/a"]).unwrap();
        assert_eq!(options.app.as_deref(), Some("notes"));
        assert_eq!((options.theme, options.shots), (Theme::Dark, Some(PathBuf::from("/tmp/a"))));
    }

    #[test]
    fn a_wrong_option_is_said_not_guessed() {
        assert!(parsed(&["--app"]).unwrap_err().contains("--app"));
        assert!(parsed(&["--theme", "blue"]).unwrap_err().contains("blue"));
        assert!(parsed(&["notes"]).unwrap_err().contains("notes"));
    }
}
