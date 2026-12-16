//! What the store's page, and an app in its window, ask to open outside
//! it: an app, in a window of its own — this program again — and a site,
//! in the person's browser, whichever it is.

use browser::app_window::StoreEffect;
use browser::{address, desktop};
use desk::app_window::Asked;
use desk::program::{complain, launch};
use gtk::gio;

/// `asked` by the page of `window`, carried out.
pub fn open(window: &gtk::Window, asked: Asked) {
    match asked {
        Asked::Address(asked) => match Place::of(&asked) {
            Place::App(name) => open_app(&name),
            Place::Site(uri) => browse(window, &uri),
            Place::Nowhere => complain(format_args!("{asked} is neither an app nor a site")),
        },
        Asked::Store(StoreEffect::Open(name)) => open_app(&name),
        Asked::Store(StoreEffect::Browse(uri)) => browse(window, &uri),
        // A phone's: a desktop has its list of apps, which the core fills.
        Asked::Store(StoreEffect::AddToHome(_)) => {}
    }
}

/// Where what an app asked to open leads.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    /// An app installed, by its name.
    App(String),
    /// A page of the web, by its address.
    Site(String),
    Nowhere,
}

impl Place {
    fn of(asked: &str) -> Self {
        if let Some(name) = desktop::installed_name(asked) {
            return Place::App(name.to_owned());
        }
        // No file, as an app's word does not open the person's; and words
        // are not searched for.
        let uri = address::resolve_searching(asked, |_| false, "").unwrap_or_default();
        let web = uri.starts_with("https://") || uri.starts_with("http://");
        if web { Place::Site(uri) } else { Place::Nowhere }
    }
}

/// The app `name` opened in a window of its own.
fn open_app(name: &str) {
    launch(&["--app", name]);
}

/// The site at `uri` opened in the person's browser.
fn browse(window: &gtk::Window, uri: &str) {
    let launcher = gtk::UriLauncher::new(uri);
    launcher.launch(Some(window), None::<&gio::Cancellable>, |opened| {
        if let Err(error) = opened {
            complain(error);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_opened_by_its_name_and_a_site_in_the_browser() {
        assert_eq!(Place::of("notes"), Place::App("notes".to_owned()));
        assert_eq!(Place::of("bek://notes"), Place::App("notes".to_owned()));
        assert_eq!(Place::of("https://bek.uz/a"), Place::Site("https://bek.uz/a".to_owned()));
        assert_eq!(Place::of("bek.uz"), Place::Site("https://bek.uz".to_owned()));
    }

    #[test]
    fn a_file_is_nobodys_to_open() {
        assert_eq!(Place::of("file:///etc/hostname"), Place::Nowhere);
        assert_eq!(Place::of("javascript:alert(1)"), Place::Nowhere);
    }
}
