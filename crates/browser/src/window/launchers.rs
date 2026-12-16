//! The app in front put among the desktop's apps, as other browsers
//! install a web app: its entry and icon made, the app opened in a window
//! of its own in place of its tab — or taken off the desktop again. An
//! installed app goes there by its name, another by its address; a
//! private window's apps do not.

use super::{Effect, Window};
use crate::desktop::{self, Launcher};

impl Window {
    /// The app in front, as the desktop would show it: none when the tab
    /// shows no app, or one not yet started, or in a private window.
    pub(super) fn launcher(&self) -> Option<Launcher> {
        if self.frame.private {
            return None;
        }
        let shown = self.tabs.current();
        let app = self.apps.get(&shown.id)?;
        let target = desktop::target(&shown.address).to_owned();
        let profile = self.profile();
        let installed = desktop::installed_name(&target).and_then(|name| profile.store.find(name));
        if let Some(kept) = installed {
            let (name, title, about) = (kept.name.clone(), kept.title.clone(), kept.about.clone());
            return Some(Launcher { target, name, title, about, picture: None });
        }
        let (name, title) = (app.name()?.to_owned(), app.title()?.to_owned());
        Some(Launcher { target, name, title, about: String::new(), picture: None })
    }

    /// The installed app `name` put on the desktop, from its page in the
    /// store; or, when it is there already, taken off. On a phone, put on
    /// its home screen.
    pub(super) fn toggle_desktop_of(&mut self, name: &str) -> Vec<Effect> {
        let profile = self.profile();
        let Some(kept) = profile.store.find(name) else {
            return Vec::new();
        };
        let launcher = Launcher {
            target: kept.name.clone(),
            name: kept.name.clone(),
            title: kept.title.clone(),
            about: kept.about.clone(),
            picture: None,
        };
        if self.frame.phone {
            return vec![Effect::AddToHome(launcher)];
        }
        let desktop = &profile.desktop;
        let done = if desktop.has(name) { desktop.remove(name) } else { desktop.add(&launcher) };
        if let Err(error) = done {
            eprintln!("bek-browser: {error}");
        }
        Vec::new()
    }

    /// The app in front put on the desktop and opened in its own window,
    /// its tab closed; or, when it is there already, taken off. On a phone,
    /// put on its home screen.
    pub(super) fn toggle_desktop(&mut self) -> Vec<Effect> {
        let Some(launcher) = self.launcher() else {
            return Vec::new();
        };
        // A phone keeps its icons itself: put there, its tab stays.
        if self.frame.phone {
            return vec![Effect::AddToHome(launcher)];
        }
        let desktop = self.profile().desktop.clone();
        if desktop.has(&launcher.target) {
            if let Err(error) = desktop.remove(&launcher.target) {
                eprintln!("bek-browser: {error}");
            }
            return Vec::new();
        }
        if let Err(error) = desktop.add(&launcher) {
            eprintln!("bek-browser: {error}");
            return Vec::new();
        }
        let tab = self.tabs.current().id;
        let mut effects = vec![Effect::LaunchApp(launcher.target)];
        effects.extend(self.close_tab(tab));
        effects
    }
}
