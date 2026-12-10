//! What the core tells the phone to do, done: a tab's page made, shown,
//! sent and closed, an app's or the web's; the clipboard; a popup opened
//! and closed; the apps' song and pickers. What only a desktop does
//! (another window, printing, the developer tools, being the default
//! browser, finding in a page) is left undone, and a video ends at once:
//! the phone plays none yet.

use browser::Effect;
use browser::Event;
use browser::apps::{PickAsk, Picked, cache_folder};
use browser::tabs::TabId;
use browser::window_buttons::WindowButton;

use super::{Shell, Stale};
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
                self.webs.open(&self.java, tab, &uri);
                self.stale.page = true;
            }
            Effect::Load { tab, uri } => self.webs.load(&self.java, tab, &uri),
            Effect::Go { tab, way } => self.webs.go(&self.java, tab, way),
            Effect::Zoom { tab, percent } => self.webs.zoom(&self.java, tab, percent),
            Effect::Show(_) => self.stale.page = true,
            Effect::Close(tab) => {
                self.native.remove(&tab);
                self.webs.close(&self.java, tab);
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
            Effect::AddToHome(launcher) => {
                let tint = launcher.tint().trim_start_matches('#');
                let color = 0xFF00_0000_u32 | u32::from_str_radix(tint, 16).unwrap_or(0x1A_73_E8);
                let color = i32::from_ne_bytes(color.to_ne_bytes());
                self.java.pin_app(&launcher.target, &launcher.title, &launcher.letter(), color);
            }
            _ => {}
        }
    }

    /// The system's picker shown for the app in `tab`: a save's data
    /// written first, for the picker to copy where the person chooses.
    pub(super) fn pick(&mut self, tab: TabId, ask: PickAsk) {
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
}
