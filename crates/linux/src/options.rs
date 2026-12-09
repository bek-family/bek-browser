//! What the browser is started with, read from its arguments: by the
//! program, to say what is wrong before anything starts, and by the
//! browser already running when another start hands it its arguments.

use std::path::{Path, PathBuf};

use crate::Theme;

/// How the browser is started.
pub const USAGE: &str = "usage: bek-browser [address…] [--private] [--theme system|light|dark] \
                         [--shot out.png] [--shots folder] | bek-browser --app name|address";

/// What the browser was started with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The pages to open, a tab each: URIs, files, hosts or words to search
    /// for. With none, the tabs left open last time, or the start page.
    pub addresses: Vec<String>,
    /// Save the window as a PNG here once the pages have loaded, and end.
    pub shot: Option<PathBuf>,
    /// Save the window into this folder each time SIGUSR1 comes.
    pub shots: Option<PathBuf>,
    /// Light or dark: as the settings say unless told.
    pub theme: Theme,
    /// A private window: nothing it visits kept.
    pub private: bool,
    /// An app to open in a window of its own, apart from the browser's,
    /// as its entry among the desktop's apps opens it: an installed app's
    /// name, or an app's address.
    pub app: Option<String>,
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
                "--app" => {
                    let app = arguments.next().ok_or("--app names an app, or its address")?;
                    options.app = Some(app);
                }
                "--theme" => {
                    let name = arguments.next().ok_or("--theme is system, light or dark")?;
                    options.theme = Theme::named(&name).ok_or(format!("no theme {name}"))?;
                }
                flag if flag.starts_with("--") => return Err(format!("no option {flag}")),
                _ => options.addresses.push(argument),
            }
        }
        Ok(options)
    }

    /// Whether this start runs a browser of its own, never handing its
    /// arguments to one already running: it takes a shot, and ends.
    #[must_use]
    pub fn alone(&self) -> bool {
        self.shot.is_some()
    }

    /// The addresses, a file named from `folder` (where another start was
    /// made) made whole: the browser running is elsewhere.
    #[must_use]
    pub fn from_folder(mut self, folder: &Path) -> Self {
        for address in &mut self.addresses {
            let file = folder.join(&*address);
            if Path::new(address).is_relative() && file.exists() {
                *address = file.to_string_lossy().into_owned();
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<Options, String> {
        Options::parse(arguments.iter().map(ToString::to_string))
    }

    #[test]
    fn addresses_a_shot_and_a_theme_are_read_in_any_order() {
        let options =
            parsed(&["--theme", "dark", "a.com", "--shot", "out.png", "b.com", "--private"])
                .unwrap();
        assert_eq!(options.addresses, ["a.com", "b.com"]);
        assert!(options.private && options.alone());
        assert_eq!(options.shot, Some(PathBuf::from("out.png")));
        assert_eq!(options.theme, Theme::Dark);
    }

    #[test]
    fn an_app_of_its_own_is_named_after_app() {
        let options = parsed(&["--app", "notes", "--theme", "light"]).unwrap();
        assert_eq!(options.app.as_deref(), Some("notes"));
        assert!(parsed(&["--app"]).unwrap_err().contains("--app"));
    }

    #[test]
    fn a_wrong_option_is_said_not_guessed() {
        assert!(parsed(&["--shot"]).unwrap_err().contains("--shot"));
        assert!(parsed(&["--theme", "blue"]).unwrap_err().contains("blue"));
        assert!(parsed(&["--zoom"]).unwrap_err().contains("--zoom"));
    }

    #[test]
    fn a_file_named_from_another_folder_is_found_there_and_a_host_is_left_alone() {
        let folder = std::env::temp_dir().join(format!("bek-options-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("page.html"), "").unwrap();
        let options =
            parsed(&["page.html", "bek.uz", "/etc/hostname"]).unwrap().from_folder(&folder);
        let page = folder.join("page.html").to_string_lossy().into_owned();
        assert_eq!(options.addresses, [page.as_str(), "bek.uz", "/etc/hostname"]);
        let _ = std::fs::remove_dir_all(folder);
    }
}
