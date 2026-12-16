//! The desktop's own file dialog, for an app's `pick`: a file to open,
//! read whole, a place to save what the app hands, written, or files to
//! copy into the app's shared folder, copied on a thread of their own;
//! what became of it handed back. In a sandbox (Flatpak) the dialog is the desktop
//! portal's, which lets the browser reach the file the person picks, and
//! that one alone.

use std::path::PathBuf;

use browser::apps::{MAX_PICKED, PickAsk, Picked};
use gtk::prelude::*;
use gtk::{gio, glib};

/// What became of a picker, by its number, for its app.
pub type Done = Box<dyn FnOnce(u32, Picked)>;

/// The dialog `ask` asks for, over `parent`; `done` told what became of
/// it.
pub fn show(parent: &gtk::Window, ask: PickAsk, done: Done) {
    let dialog = gtk::FileDialog::builder().modal(true).build();
    match ask {
        PickAsk::Open { id, types } => {
            filter(&dialog, &types);
            dialog.open(Some(parent), None::<&gio::Cancellable>, move |chosen| match chosen {
                Ok(file) => read(&file, Box::new(move |picked| done(id, picked))),
                Err(error) => done(id, refused(&error)),
            });
        }
        PickAsk::Save { id, name, data } => {
            dialog.set_initial_name(Some(&name));
            dialog.save(Some(parent), None::<&gio::Cancellable>, move |chosen| match chosen {
                Ok(file) => write(&file, data, Box::new(move |picked| done(id, picked))),
                Err(error) => done(id, refused(&error)),
            });
        }
        PickAsk::CopyIn { id, types, folder } => {
            filter(&dialog, &types);
            let cancellable = None::<&gio::Cancellable>;
            dialog.open_multiple(Some(parent), cancellable, move |chosen| match chosen {
                Ok(files) => copy_in(&files, folder, Box::new(move |picked| done(id, picked))),
                Err(error) => done(id, refused(&error)),
            });
        }
    }
}

/// The dialog made to show the files of `types` (MIME types, or endings:
/// `.txt`); every file for none.
fn filter(dialog: &gtk::FileDialog, types: &[String]) {
    if types.is_empty() {
        return;
    }
    let filter = gtk::FileFilter::new();
    for kind in types {
        match kind.strip_prefix('.') {
            Some(ending) => filter.add_suffix(ending),
            None => filter.add_mime_type(kind),
        }
    }
    filter.set_name(Some(&types.join(", ")));
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));
}

/// What a dialog closed without a file came to: given up, or failed.
fn refused(error: &glib::Error) -> Picked {
    if error.matches(gtk::DialogError::Dismissed) || error.matches(gtk::DialogError::Cancelled) {
        Picked::Cancelled
    } else {
        Picked::Failed(error.message().to_owned())
    }
}

/// The name `file` is shown by: its last part.
fn name_of(file: &gio::File) -> String {
    file.basename().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `file` read whole, once its size is known to be one an app may hold.
fn read(file: &gio::File, done: Box<dyn FnOnce(Picked)>) {
    let attributes = gio::FILE_ATTRIBUTE_STANDARD_SIZE;
    let flags = gio::FileQueryInfoFlags::NONE;
    let opened = file.clone();
    let priority = glib::Priority::DEFAULT;
    file.query_info_async(attributes, flags, priority, None::<&gio::Cancellable>, move |info| {
        let size = match info {
            Ok(info) => u64::try_from(info.size()).unwrap_or(u64::MAX),
            Err(error) => return done(Picked::Failed(error.message().to_owned())),
        };
        if size > MAX_PICKED as u64 {
            return done(Picked::Failed(format!("{} is larger than 64 MiB", name_of(&opened))));
        }
        let name = name_of(&opened);
        opened.load_contents_async(None::<&gio::Cancellable>, move |loaded| {
            done(match loaded {
                Ok((data, _)) if data.len() <= MAX_PICKED => {
                    Picked::Opened { name, data: data.to_vec() }
                }
                Ok(_) => Picked::Failed(format!("{name} is larger than 64 MiB")),
                Err(error) => Picked::Failed(error.message().to_owned()),
            });
        });
    });
}

/// The files of `picked` copied into `folder`, each under a name free
/// there, on a thread of their own: a large song takes a while.
fn copy_in(picked: &gio::ListModel, folder: PathBuf, done: Box<dyn FnOnce(Picked)>) {
    let sources: Vec<(Option<PathBuf>, String)> = (0..picked.n_items())
        .filter_map(|at| picked.item(at).and_downcast::<gio::File>())
        .map(|file| (file.path(), name_of(&file)))
        .collect();
    let copying = gio::spawn_blocking(move || {
        let mut names = Vec::new();
        for (source, name) in sources {
            let source = source.ok_or_else(|| format!("{name} is not on this computer"))?;
            let copied = browser::apps::copy_into(&source, &folder, &name);
            names.push(copied.map_err(|error| format!("{name}: {error}"))?);
        }
        Ok::<_, String>(names)
    });
    glib::MainContext::default().spawn_local(async move {
        done(match copying.await {
            Ok(Ok(names)) => Picked::Copied(names),
            Ok(Err(why)) => Picked::Failed(why),
            Err(_) => Picked::Failed("the copying stopped".to_owned()),
        });
    });
}

/// `data` written to `file`, in place of what it held.
fn write(file: &gio::File, data: Vec<u8>, done: Box<dyn FnOnce(Picked)>) {
    let name = name_of(file);
    let flags = gio::FileCreateFlags::REPLACE_DESTINATION;
    file.replace_contents_async(
        data,
        None,
        false,
        flags,
        None::<&gio::Cancellable>,
        move |written| {
            done(match written {
                Ok(_) => Picked::Saved(name),
                Err((_, error)) => Picked::Failed(error.message().to_owned()),
            });
        },
    );
}
