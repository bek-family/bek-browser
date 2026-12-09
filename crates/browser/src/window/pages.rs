//! What pages say about themselves, and what becomes of downloads: each
//! kept on its tab, some asking the person a question, some opening tabs.

use super::{Effect, Outcome, Window, record};
use crate::downloads;
use crate::popup::Kind;
use crate::prompts::{self, Prompt, Question};
use crate::tabs::TabId;

impl Window {
    pub(super) fn page_said(&mut self, id: TabId, news: super::News) -> Outcome {
        use super::News;
        let front = self.tabs.current().id == id;
        let effects = match news {
            News::Created => self.adopt(id),
            News::OpenBehind(uri) => {
                let tab = self.tabs.open_after(id, &uri, false);
                self.open_page(tab, &uri)
            }
            News::CloseRequested => self.close_tab(id),
            News::App { uri, here } => self.app_from_page(id, &uri, here),
            News::Asks { id: asked, permission } => {
                self.ask(id, asked, Question::Permission(permission));
                Vec::new()
            }
            News::Untrusted { id: asked, uri } => {
                if let Some(tab) = self.tabs.get_mut(id) {
                    tab.failed = true;
                }
                let host = prompts::host_of(&uri).to_owned();
                self.prompts.ask(Prompt {
                    id: asked,
                    tab: id,
                    host,
                    question: Question::Certificate,
                });
                Vec::new()
            }
            News::Found(count) => {
                if let (true, Some(find)) = (front, &mut self.find) {
                    find.matches = Some(count);
                }
                Vec::new()
            }
            other => {
                self.keep(id, other);
                Vec::new()
            }
        };
        Outcome { effects, handled: true }
    }

    pub(super) fn download_said(&mut self, id: u64, news: downloads::News) -> Outcome {
        let started = matches!(news, downloads::News::Started(_));
        self.downloads.told(id, news);
        // A download that starts shows the list, so that the person sees
        // where it went, as other browsers show it.
        let effects = if started && self.popup.is_none() {
            self.open_popup(Kind::Downloads)
        } else {
            Vec::new()
        };
        Outcome { effects, handled: true }
    }

    /// What a page says of itself kept on its tab.
    fn keep(&mut self, id: TabId, news: super::News) {
        use super::News;
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        match news {
            News::Title(title) => {
                if title != tab.title && !tab.failed {
                    record(&self.profile, &mut self.own_history, |history| {
                        history.titled(&tab.address, &title);
                    });
                }
                tab.title = title;
            }
            News::Address(address) => {
                tab.failed &= address == tab.address;
                tab.address = address;
            }
            News::Failed => tab.failed = true,
            News::Loading(loading) => {
                if tab.loading && !loading && !tab.failed {
                    record(&self.profile, &mut self.own_history, |history| {
                        history.visited(&tab.address, now());
                        history.titled(&tab.address, &tab.title);
                    });
                }
                tab.loading = loading;
            }
            News::Progress(percent) => tab.progress = percent.min(100),
            News::History { back, forward } => tab.history = crate::tabs::History { back, forward },
            News::Icon(icon) => {
                tab.icon = icon;
                tab.icon_serial += 1;
            }
            News::Zoom(percent) => tab.zoom = percent,
            News::Trusted(trusted) => tab.trusted = trusted,
            News::AppLink(link) => tab.app_link = link.filter(|link| crate::address::is_app(link)),
            _ => {}
        }
    }

    /// The app a page led to opened: in its tab, in place of the page,
    /// when `here`; else in a tab after it, in front.
    fn app_from_page(&mut self, page: TabId, uri: &str, here: bool) -> Vec<Effect> {
        let mut effects = self.close_find();
        let tab = if here {
            if let Some(tab) = self.tabs.get_mut(page) {
                tab.shows_app(uri);
            }
            self.forget_page(page);
            effects.push(Effect::Close(page));
            page
        } else {
            self.tabs.open_after(page, uri, true)
        };
        effects.extend(self.open_app(tab, uri));
        effects.extend([Effect::Show(tab), Effect::FocusPage(tab)]);
        effects
    }

    /// The page the platform made for a page of `opener`'s, a tab just
    /// after it, in front.
    fn adopt(&mut self, opener: TabId) -> Vec<Effect> {
        let mut effects = self.close_find();
        let tab = self.tabs.open_after(opener, crate::address::BLANK, true);
        effects.extend([Effect::Adopt(tab), Effect::Show(tab), Effect::FocusPage(tab)]);
        effects
    }

    /// Question `asked` of the page in `tab`, about its site.
    fn ask(&mut self, tab: TabId, asked: u64, question: Question) {
        let address =
            self.tabs.all().iter().find(|shown| shown.id == tab).map(|t| t.address.clone());
        let host = prompts::host_of(&address.unwrap_or_default()).to_owned();
        self.prompts.ask(Prompt { id: asked, tab, host, question });
    }

    /// The question shown answered.
    pub(super) fn answer(&mut self, allow: bool) -> Vec<Effect> {
        let Some(id) = self.prompts.shown(self.tabs.current().id).map(|prompt| prompt.id) else {
            return Vec::new();
        };
        self.prompts.answer(id);
        vec![Effect::Answer { id, allow }]
    }
}

/// Now, in seconds since 1970.
fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
}
