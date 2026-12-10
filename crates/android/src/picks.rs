//! The apps' pickers (`pick`), shown by the system (`Pickers.java`): a
//! file to open, read and handed to the app; files copied into one of the
//! shared folders; or a place the app's data is saved to. Each is asked
//! about until it closes, and what the Java side said of it made the
//! app's answer.

use std::path::{Path, PathBuf};

use browser::apps::{MAX_PICKED, Picked, copy_into};

/// What a picker was for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A file to open.
    Open,
    /// Files to copy into the folder.
    CopyIn(PathBuf),
    /// A place to save to.
    Save,
}

/// What `said` (the Java side's words for a picker closed) is to the app
/// that asked for a picker of `kind`: the file read, the files copied in,
/// the name saved under. The copies the Java side made are removed.
#[must_use]
pub fn answer(kind: &Kind, said: &[String]) -> Picked {
    let files: Vec<(&str, &str)> = said
        .get(1..)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[file, name]| (file.as_str(), name.as_str()))
        .collect();
    let answer = match (said.first().map(String::as_str), kind) {
        (Some("cancelled"), _) => Picked::Cancelled,
        (Some("saved"), _) => Picked::Saved(said.get(1).cloned().unwrap_or_default()),
        (Some("opened"), Kind::Open) => opened(files.first().copied()),
        (Some("opened"), Kind::CopyIn(folder)) => copied(&files, folder),
        _ => Picked::Failed(said.get(1).cloned().unwrap_or_else(|| "the picker failed".to_owned())),
    };
    for (file, _) in files {
        let _ = std::fs::remove_file(file);
    }
    answer
}

/// The file picked to open, read.
fn opened(file: Option<(&str, &str)>) -> Picked {
    let Some((file, name)) = file else {
        return Picked::Cancelled;
    };
    match std::fs::read(file) {
        Ok(data) if data.len() <= MAX_PICKED => Picked::Opened { name: name.to_owned(), data },
        Ok(_) => Picked::Failed(format!("{name} is larger than an app may open")),
        Err(error) => Picked::Failed(format!("{name}: {error}")),
    }
}

/// The files picked copied into `folder`, by the names their copies have.
fn copied(files: &[(&str, &str)], folder: &Path) -> Picked {
    let mut names = Vec::new();
    for (file, name) in files {
        match copy_into(Path::new(file), folder, name) {
            Ok(copy) => names.push(copy),
            Err(error) => return Picked::Failed(format!("{name}: {error}")),
        }
    }
    Picked::Copied(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_file_opened_is_read_and_its_copy_removed() {
        let folder = std::env::temp_dir().join(format!("bek-picks-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let copy = folder.join("0");
        std::fs::write(&copy, b"text").unwrap();
        let answer = answer(&Kind::Open, &said(&["opened", copy.to_str().unwrap(), "a.txt"]));
        assert_eq!(answer, Picked::Opened { name: "a.txt".into(), data: b"text".to_vec() });
        assert!(!copy.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn files_copied_in_keep_their_names_and_a_taken_one_is_numbered() {
        let folder = std::env::temp_dir().join(format!("bek-copies-{}", std::process::id()));
        let into = folder.join("Music");
        std::fs::create_dir_all(&into).unwrap();
        std::fs::write(into.join("song.mp3"), b"old").unwrap();
        let (first, second) = (folder.join("0"), folder.join("1"));
        std::fs::write(&first, b"one").unwrap();
        std::fs::write(&second, b"two").unwrap();
        let words =
            ["opened", first.to_str().unwrap(), "song.mp3", second.to_str().unwrap(), "b.mp3"];
        let answer = answer(&Kind::CopyIn(into.clone()), &said(&words));
        assert_eq!(answer, Picked::Copied(vec!["song (2).mp3".into(), "b.mp3".into()]));
        assert_eq!(std::fs::read(into.join("song (2).mp3")).unwrap(), b"one");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_picker_closed_saved_or_failing_says_so() {
        assert_eq!(answer(&Kind::Open, &said(&["cancelled"])), Picked::Cancelled);
        assert_eq!(
            answer(&Kind::Save, &said(&["saved", "notes.txt"])),
            Picked::Saved("notes.txt".into())
        );
        assert_eq!(answer(&Kind::Open, &said(&["failed", "gone"])), Picked::Failed("gone".into()));
        assert_eq!(answer(&Kind::Open, &said(&["opened"])), Picked::Cancelled, "nothing picked");
    }
}
