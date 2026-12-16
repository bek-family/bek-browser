//! Bek apps among the desktop's own, as other browsers put web apps
//! there: an app given an entry of its own in the desktop's list of apps
//! (a `.desktop` file in `$XDG_DATA_HOME/applications`), with its icon —
//! its letter on its colour, as the start page draws it — which opens it
//! in a window of its own, apart from the browser's
//! (`bek-browser --app <name or address>`). The window goes by the entry's
//! name, so that the desktop shows it as that app, not as the browser.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use crate::address;
use crate::apps::write_whole;

/// The browser's name on the desktop; an app's entry and window are named
/// after it.
pub const BROWSER_ID: &str = "io.github.bek_family.Browser";

/// An app to put among the desktop's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launcher {
    /// What `--app` opens: an installed app's name, or an app's address.
    pub target: String,
    /// The app's own name (`notes`), which picks its icon's colour.
    pub name: String,
    pub title: String,
    pub about: String,
    /// The file of its icon, a PNG, when it has one; else its icon is its
    /// letter.
    pub picture: Option<PathBuf>,
}

impl Launcher {
    /// Its icon's colour, as the start page draws its tile: `#rrggbb`.
    #[must_use]
    pub fn tint(&self) -> &'static str {
        crate::start::tint(&self.name)
    }

    /// Its icon's letter: its title's first, upper case.
    #[must_use]
    pub fn letter(&self) -> String {
        self.title.chars().next().map(char::to_uppercase).map(String::from_iter).unwrap_or_default()
    }
}

/// Where the entries go, where their icons go, and the program they run;
/// nowhere for a test's window.
#[derive(Clone, Debug, Default)]
pub struct Desktop {
    places: Option<Places>,
}

#[derive(Clone, Debug)]
struct Places {
    entries: PathBuf,
    icons: PathBuf,
    /// The browser as the desktop runs it, before `--app`: its program's
    /// path, or Flatpak's run of it.
    program: Vec<String>,
    /// The program whose absence hides the entries: the browser's own,
    /// unless Flatpak runs it.
    tried: Option<PathBuf>,
}

impl Desktop {
    /// This computer's desktop: the user's list of apps, the browser's
    /// data folder for the icons, and the browser running now — from its
    /// Flatpak, when it runs in one.
    #[must_use]
    pub fn of_this_computer() -> Self {
        let icons = crate::apps::data_folder().join("icons");
        let (entries, program, tried) = if let Ok(id) = std::env::var("FLATPAK_ID") {
            // The sandbox's data folder is its own; the desktop reads the
            // user's, which the Flatpak is let write entries in.
            let data = std::env::var_os("HOST_XDG_DATA_HOME")
                .map(PathBuf::from)
                .filter(|folder| folder.is_absolute())
                .unwrap_or_else(|| crate::apps::home().join(".local/share"));
            (data, vec!["flatpak".to_owned(), "run".to_owned(), id], None)
        } else {
            let Ok(program) = std::env::current_exe() else {
                return Self::default();
            };
            let data = crate::apps::xdg("XDG_DATA_HOME", ".local/share");
            (data, vec![program.to_string_lossy().into_owned()], Some(program))
        };
        let entries = entries.join("applications");
        Self { places: Some(Places { entries, icons, program, tried }) }
    }

    /// A desktop whose entries and icons go in `folder`, run by `program`:
    /// what a test has.
    #[must_use]
    pub fn in_folder(folder: &Path, program: &str) -> Self {
        let places = Places {
            entries: folder.join("applications"),
            icons: folder.join("icons"),
            program: vec![program.to_owned()],
            tried: Some(PathBuf::from(program)),
        };
        Self { places: Some(places) }
    }

    /// Whether `target` has its entry.
    #[must_use]
    pub fn has(&self, target: &str) -> bool {
        self.places.as_ref().is_some_and(|places| places.entry(target).is_file())
    }

    /// `launcher`'s app put among the desktop's apps: its icon, and its
    /// entry, which runs the browser with `--app`.
    ///
    /// # Errors
    ///
    /// When there is no desktop to put it on, or its files cannot be
    /// written.
    pub fn add(&self, launcher: &Launcher) -> io::Result<()> {
        let places = self.places.as_ref().ok_or_else(|| io::Error::other("no desktop"))?;
        let icon = places.icon(&launcher.target, launcher.picture.is_some());
        match launcher.picture.as_deref().and_then(|picture| std::fs::read(picture).ok()) {
            Some(picture) => write_whole(&icon, &picture)?,
            None => write_whole(&icon, icon_svg(launcher).as_bytes())?,
        }
        write_whole(&places.entry(&launcher.target), places.entry_text(launcher, &icon).as_bytes())
    }

    /// `target`'s entry and its icon taken away, if it has them.
    ///
    /// # Errors
    ///
    /// When they are there but cannot be removed.
    pub fn remove(&self, target: &str) -> io::Result<()> {
        let Some(places) = &self.places else {
            return Ok(());
        };
        let icons = [true, false].map(|picture| places.icon(target, picture));
        for file in [places.entry(target)].into_iter().chain(icons) {
            match std::fs::remove_file(file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

impl Places {
    fn entry(&self, target: &str) -> PathBuf {
        self.entries.join(format!("{}.desktop", id(target)))
    }

    /// Where `target`'s icon goes: a picture of its own, or its letter.
    fn icon(&self, target: &str, picture: bool) -> PathBuf {
        let kind = if picture { "png" } else { "svg" };
        self.icons.join(format!("{}.{kind}", id(target)))
    }

    /// The `.desktop` file of `launcher`'s app, its icon at `icon`.
    fn entry_text(&self, launcher: &Launcher, icon: &Path) -> String {
        let mut arguments = self.program.clone();
        arguments.extend(["--app".to_owned(), target(&launcher.target).to_owned()]);
        let mut text = String::from("[Desktop Entry]\nType=Application\n");
        let _ = writeln!(text, "Name={}", value(&launcher.title));
        if !launcher.about.is_empty() {
            let _ = writeln!(text, "Comment={}", value(&launcher.about));
        }
        let _ = writeln!(text, "Icon={}", value(&icon.to_string_lossy()));
        let _ = writeln!(text, "Exec={}", value(&exec(&arguments)));
        if let Some(tried) = &self.tried {
            let _ = writeln!(text, "TryExec={}", value(&tried.to_string_lossy()));
        }
        let _ = writeln!(text, "Terminal=false\nStartupNotify=true");
        let _ = writeln!(text, "StartupWMClass={}", id(&launcher.target));
        let _ = writeln!(text, "X-Bek-App={}", value(target(&launcher.target)));
        text
    }
}

/// What `--app` is given for `text`: an installed app's name as it is (an
/// address of one, `bek://notes`, made its name), anything else as it is.
#[must_use]
pub fn target(text: &str) -> &str {
    address::installed_app(text).unwrap_or(text)
}

/// The installed app `text` names, if it names one rather than an address.
#[must_use]
pub fn installed_name(text: &str) -> Option<&str> {
    let name = target(text);
    let lawful = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    lawful.then_some(name)
}

/// The name `target`'s app goes by on the desktop, its entry's and its
/// window's: `io.github.bek_family.Browser.app_notes` for an installed app;
/// for an address, one made from it, the same each time.
#[must_use]
pub fn id(target: &str) -> String {
    match installed_name(target) {
        Some(name) => format!("{BROWSER_ID}.app_{}", name.replace('-', "_")),
        None => format!("{BROWSER_ID}.app_{:016x}", fnv(target.as_bytes())),
    }
}

/// FNV-1a's 64-bit hash: short, and the same on every computer.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// An app's icon: its title's first letter on the colour its name picks,
/// in a square with round corners.
fn icon_svg(launcher: &Launcher) -> String {
    let letter = xml(&launcher.letter());
    let tint = launcher.tint();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"128\" height=\"128\" \
         viewBox=\"0 0 128 128\">\n\
         <rect x=\"8\" y=\"8\" width=\"112\" height=\"112\" rx=\"28\" fill=\"{tint}\"/>\n\
         <text x=\"64\" y=\"86\" text-anchor=\"middle\" font-family=\"Inter, Cantarell, \
         sans-serif\" font-size=\"60\" font-weight=\"600\" fill=\"#ffffff\">{letter}</text>\n\
         </svg>\n"
    )
}

/// `text` as XML's text: its markup characters escaped.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `text` as a desktop entry's value: one line, its backslashes doubled.
fn value(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// A desktop entry's `Exec` of `arguments`: each with a character the
/// desktop reads (a space, a quote, `$`…) quoted, `%` doubled so that it
/// is not a field code. Its value's own escaping is [`value`]'s.
fn exec(arguments: &[String]) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"/._+,:=@-".contains(&byte);
    let quoted = arguments.iter().map(|argument| {
        let argument = argument.replace('%', "%%");
        if !argument.is_empty() && argument.bytes().all(plain) {
            return argument;
        }
        let mut out = String::from("\"");
        for character in argument.chars() {
            if matches!(character, '"' | '`' | '$' | '\\') {
                out.push('\\');
            }
            out.push(character);
        }
        out.push('"');
        out
    });
    quoted.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes() -> Launcher {
        Launcher {
            target: "bek://notes".into(),
            name: "notes".into(),
            title: "Notes & more".into(),
            about: "Write\nthings down".into(),
            picture: None,
        }
    }

    #[test]
    fn an_app_is_put_on_the_desktop_with_its_icon_and_taken_off() {
        let folder = std::env::temp_dir().join(format!("bek-desktop-{}", std::process::id()));
        let desktop = Desktop::in_folder(&folder, "/opt/bek browser/bek-browser");
        assert!(!desktop.has("notes"));
        desktop.add(&notes()).unwrap();
        assert!(desktop.has("notes") && desktop.has("bek://notes"), "by its name or address");
        let id = "io.github.bek_family.Browser.app_notes";
        let entry = std::fs::read_to_string(folder.join(format!("applications/{id}.desktop")));
        let entry = entry.unwrap();
        let icon = folder.join(format!("icons/{id}.svg"));
        for line in [
            "Name=Notes & more",
            "Comment=Write\\nthings down",
            &format!("Icon={}", icon.display()),
            "Exec=\"/opt/bek browser/bek-browser\" --app notes",
            "TryExec=/opt/bek browser/bek-browser",
            &format!("StartupWMClass={id}"),
        ] {
            assert!(entry.lines().any(|kept| kept == line), "{line} in\n{entry}");
        }
        let svg = std::fs::read_to_string(&icon).unwrap();
        assert!(svg.contains(">N</text>") && svg.contains(crate::start::tint("notes")), "{svg}");
        desktop.remove("notes").unwrap();
        assert!(!desktop.has("notes") && !icon.exists());
        desktop.remove("notes").unwrap();
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_address_is_quoted_and_named_by_its_hash() {
        let arguments = ["/usr/bin/bek-browser", "--app", "https://bek.uz/my%20app.wasm?a=1&b=$x"];
        let arguments: Vec<String> = arguments.map(String::from).into();
        assert_eq!(
            exec(&arguments),
            "/usr/bin/bek-browser --app \"https://bek.uz/my%%20app.wasm?a=1&b=\\$x\""
        );
        assert_eq!(value(&exec(&["a\"b\\c".to_owned()])), "\"a\\\\\"b\\\\\\\\c\"");
        let id = id("https://bek.uz/app.wasm");
        assert!(id.starts_with("io.github.bek_family.Browser.app_") && id.len() == 49, "{id}");
        assert_eq!(super::id("https://bek.uz/app.wasm"), id, "the same each time");
        assert_eq!(super::id("todo-cs"), "io.github.bek_family.Browser.app_todo_cs");
        assert_eq!(installed_name("bek://2048"), Some("2048"));
        assert_eq!(installed_name("/home/u/a.wasm"), None);
    }

    #[test]
    fn a_letter_that_is_markup_is_escaped_and_a_test_desktop_writes_nothing() {
        let launcher = Launcher {
            target: "x".into(),
            name: "x".into(),
            title: "<b>".into(),
            about: String::new(),
            picture: None,
        };
        assert!(icon_svg(&launcher).contains(">&lt;</text>"));
        let nowhere = Desktop::default();
        assert!(nowhere.add(&notes()).is_err() && !nowhere.has("notes"));
        assert!(nowhere.remove("notes").is_ok());
    }
}
