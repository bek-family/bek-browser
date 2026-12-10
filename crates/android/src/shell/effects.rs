//! What the core tells the phone to do, done: a tab's page made, shown and
//! closed; the clipboard; a popup opened and closed; the apps' song and
//! pickers; another app for the web's addresses, which the browser shows
//! no page of its own for yet. What only a desktop does (another window,
//! printing, the developer tools, being the default browser) is left
//! undone, and a video ends at once: the phone plays none yet.

use browser::Effect;
use browser::Event;
use browser::apps::{PickAsk, Picked, cache_folder};
use browser::tabs::TabId;
use browser::window_buttons::WindowButton;

use super::{Life, Shell, Stale};
use crate::picks::Kind;
use crate::screen::Popup;

impl Shell {
    pub(super) fn carry_out(&mut self, effect: Effect) {
        match effect {
            Effect::OpenApp(tab) => {
                self.native.insert(tab);
                self.stale.page = true;
            }
            Effect::Open { tab, uri } => {
                self.native.remove(&tab);
                self.visit(&uri);
            }
            Effect::Load { uri, .. } => self.visit(&uri),
            Effect::Show(_) => self.stale.page = true,
            Effect::Close(tab) => {
                self.native.remove(&tab);
                self.stale.page = true;
            }
            Effect::FocusBar => {
                let blurred = self.finger.blur();
                self.queue.extend(blurred);
            }
            Effect::Copy(text) => self.java.copy(&text, false),
            Effect::CopySecret(text) => self.java.copy(&text, true),
            Effect::Paste => {
                if let Some(text) = self.java.paste() {
                    self.queue.push_back(Event::Pasted(text));
                }
            }
            other => self.carry_out_more(other),
        }
    }

    fn carry_out_more(&mut self, effect: Effect) {
        match effect {
            Effect::OpenPopup { anchor, size, grabs } => {
                self.screen.popup = Some(Popup::new(anchor, size, grabs));
                self.stale.popup = true;
            }
            Effect::ClosePopup => {
                self.screen.close_popup();
                self.stale = Stale::ALL;
            }
            Effect::Shared => {
                self.restyle();
                self.queue.push_back(Event::Tick);
            }
            // The last tab closed: the browser goes behind the other apps,
            // as a phone's apps do.
            Effect::Window(WindowButton::Close) => self.java.to_back(),
            Effect::Pick { tab, ask } => self.pick(tab, ask),
            Effect::Audio { ask, .. } => {
                let view = self.media.ask(&self.java, ask);
                self.queue.push_back(Event::Audio(view));
            }
            Effect::Video { tab, .. } => self.queue.push_back(Event::VideoEnded(tab)),
            _ => {}
        }
    }

    /// The system's picker shown for the app in `tab`: a save's data
    /// written first, for the picker to copy where the person chooses.
    fn pick(&mut self, tab: TabId, ask: PickAsk) {
        let id = ask.id();
        let kind = match ask {
            PickAsk::Open { types, .. } => {
                self.java.pick(id, &types, false, None);
                Kind::Open
            }
            PickAsk::CopyIn { types, folder, .. } => {
                self.java.pick(id, &types, true, None);
                Kind::CopyIn(folder)
            }
            PickAsk::Save { name, data, .. } => {
                let folder = cache_folder().join("saving");
                let file = folder.join(id.to_string());
                let written =
                    std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&file, data));
                if let Err(error) = written {
                    let picked = Picked::Failed(error.to_string());
                    self.queue.push_back(Event::Picked { tab, id, picked });
                    return;
                }
                self.java.pick(id, &[], false, Some((&file.to_string_lossy(), &name)));
                Kind::Save
            }
        };
        self.picking.push((tab, id, kind));
    }

    /// A web page's address, opened by the phone's own browser: this one
    /// draws no web pages yet. Not for the tabs a session restores.
    fn visit(&mut self, uri: &str) {
        if self.life == Life::Running {
            self.java.view(uri);
        }
    }
}
