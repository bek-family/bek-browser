//! Files the pages download, into the desktop's Downloads folder under a
//! name no file there has yet, told to the window whose page began them.

use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use browser::Event;
use browser::downloads::{self, News};
use gtk::glib;

use crate::shell::Shell;

/// `download` followed for `shell`: where it goes, how far it has come.
pub fn follow(shell: &Rc<Shell>, download: &webkit::Download) {
    let id = shell.number();
    shell.downloads.borrow_mut().insert(id, download.clone());
    let told = Rc::downgrade(shell);
    download.connect_decide_destination(move |download, suggested| {
        let folder = folder();
        if let Err(error) = std::fs::create_dir_all(&folder) {
            eprintln!("bek-browser: {}: {error}", folder.display());
        }
        let path = downloads::destination(&folder, suggested, Path::exists);
        download.set_destination(&path.to_string_lossy());
        tell(&told, id, News::Started(path));
        true
    });
    let told = Rc::downgrade(shell);
    download.connect_estimated_progress_notify(move |download| {
        let percent = (download.estimated_progress() * 100.0).round().clamp(0.0, 100.0) as u8;
        tell(&told, id, News::Progress(percent));
    });
    let told = Rc::downgrade(shell);
    download.connect_failed(move |_, error| {
        eprintln!("bek-browser: a download failed: {error}");
        tell(&told, id, News::Failed);
    });
    let told = Rc::downgrade(shell);
    download.connect_finished(move |download| {
        // WebKit says a failed download finished too, after it failed.
        if download.destination().is_some() && download.estimated_progress() >= 1.0 {
            tell(&told, id, News::Done);
        }
    });
}

/// The desktop's Downloads folder; `~/Downloads` when it names none.
fn folder() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Downloads)
        .unwrap_or_else(|| glib::home_dir().join("Downloads"))
}

fn tell(shell: &Weak<Shell>, id: u64, news: News) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::Download { id, news });
    }
}
