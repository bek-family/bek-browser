//! The popups the bar opens — the menu, the list of downloads — one at a
//! time: what they show, and what a click on them does.

use super::{Effect, Outcome, Window};
use crate::chrome::Control;
use crate::downloads::State;
use crate::input::Pointer;
use crate::keys::Command;
use crate::popup::{Item, Kind, Popup};

/// The bar's button that opens a popup, which hangs below it.
#[must_use]
pub fn opener(kind: Kind) -> Control {
    match kind {
        Kind::Menu => Control::Menu,
        Kind::Downloads => Control::Downloads,
        Kind::Suggestions => Control::Address,
    }
}

impl Window {
    /// How large the open popup's page is now: the platform's window
    /// follows it as rows come.
    pub fn popup_size(&mut self) -> Option<(f32, f32)> {
        let popup = self.popup.as_mut()?;
        Some(popup.size(&mut self.fonts, false))
    }

    /// The popup `kind` opened, or closed when it is the one open.
    pub(super) fn toggle_popup(&mut self, kind: Kind) -> Vec<Effect> {
        if self.popup.as_ref().is_some_and(|popup| popup.kind == kind) {
            return self.close_popup();
        }
        self.open_popup(kind)
    }

    /// The popup `kind` opened below its button, in place of one open.
    pub(super) fn open_popup(&mut self, kind: Kind) -> Vec<Effect> {
        let mut effects = self.close_popup();
        // The bar as it is now first: a download's button may have just
        // come, and the popup hangs from it.
        self.refresh();
        let Some(anchor) = self.chrome.place_of(&mut self.fonts, opener(kind)) else {
            return effects;
        };
        let made = Popup::new(kind, self.language).and_then(|mut popup| {
            if kind == Kind::Suggestions {
                popup.set_width(anchor.width)?;
            }
            Ok(popup)
        });
        match made {
            Ok(popup) => self.popup = Some(popup),
            Err(error) => {
                eprintln!("bek-browser: {error}");
                return effects;
            }
        }
        self.refresh_popup();
        let size = self.popup_size().unwrap_or_default();
        effects.push(Effect::OpenPopup { anchor, size, grabs: kind != Kind::Suggestions });
        effects
    }

    pub(super) fn close_popup(&mut self) -> Vec<Effect> {
        match self.popup.take() {
            Some(_) => vec![Effect::ClosePopup],
            None => Vec::new(),
        }
    }

    /// The open popup made to show the window as it is now.
    pub(super) fn refresh_popup(&mut self) {
        let launcher = self.launcher();
        let Some(popup) = &mut self.popup else {
            return;
        };
        let shown = match popup.kind {
            Kind::Menu => {
                let profile = self.profile.borrow();
                let version = match profile.updates.state() {
                    crate::updates::State::Available(release) => Some(release.version.as_str()),
                    _ => None,
                };
                let on_desktop = launcher.map(|app| profile.desktop.has(&app.target));
                popup
                    .show_zoom(self.tabs.current().zoom)
                    .and_then(|()| popup.show_update(version))
                    .and_then(|()| popup.show_desktop(on_desktop, self.frame.phone))
                    .and_then(|()| popup.show_phone(self.frame.phone))
            }
            Kind::Downloads => popup.show_downloads(self.downloads.all()),
            Kind::Suggestions => popup.show_suggestions(&self.suggestions, self.selected),
        };
        if let Err(error) = shown {
            eprintln!("bek-browser: {error}");
        }
        self.redraws.popup = true;
    }

    /// The mouse over the open popup: an item acts when released over it.
    pub(super) fn popup_pointer(&mut self, action: Pointer, at: (f32, f32)) -> Outcome {
        let Some(popup) = &mut self.popup else {
            return Outcome::default();
        };
        let effects = match action {
            Pointer::Press { .. } => {
                popup.press(&mut self.fonts, Some(at));
                Vec::new()
            }
            Pointer::Release { .. } => {
                popup.press(&mut self.fonts, None);
                let item = popup.item_at(&mut self.fonts, at);
                item.map_or_else(Vec::new, |item| self.act(item))
            }
            Pointer::Move | Pointer::Leave => {
                let at = (action == Pointer::Move).then_some(at);
                self.redraws.popup |= popup.hover(&mut self.fonts, at).1;
                Vec::new()
            }
        };
        Outcome::taken(effects)
    }

    /// What a popup's item does. Zooming keeps the menu open, to zoom
    /// again; everything else closes it first.
    fn act(&mut self, item: Item) -> Vec<Effect> {
        if let Item::Command(command @ (Command::ZoomIn | Command::ZoomOut)) = item {
            return self.command(command);
        }
        let mut effects = self.close_popup();
        effects.extend(match item {
            Item::Command(command) => self.command(command),
            Item::Open(id) => self
                .downloads
                .get(id)
                .filter(|download| download.state == State::Done)
                .map(|download| vec![Effect::OpenFile(download.path.clone())])
                .unwrap_or_default(),
            Item::Suggestion(place) => self.go_to_suggestion(place),
            Item::Show(id) => {
                let shown = self.downloads.get(id).map(|download| download.path.clone());
                shown.map(|path| vec![Effect::ShowFile(path)]).unwrap_or_default()
            }
        });
        effects
    }
}
