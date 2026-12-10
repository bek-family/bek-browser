//! The web's pages on a phone: a WebView a tab (`WebPanes.java`) over the
//! page's place, the one of the tab in front shown; a popup of the bar is
//! shown over it in a layer of its own (`PopupLayer.java`). What the page in front
//! says of itself is asked four times a second and handed to the core as
//! the desktop's WebKit tells it: its address, its title, how far it has
//! loaded, where it can go, an app a link led to.

use browser::tabs::TabId;
use browser::{Event, News};

/// What a page last said of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    address: String,
    title: String,
    loading: bool,
    progress: u8,
    back: bool,
    forward: bool,
}

/// What `words` (`WebPanes.java`'s news: address, title, loading,
/// progress, back, forward, app) tell the core of `tab`'s page, as far as
/// they differ from what it `last` said.
#[must_use]
pub fn news(tab: TabId, words: &[String], last: &mut Said) -> Vec<Event> {
    let [address, title, loading, progress, back, forward, app] = words else {
        return Vec::new();
    };
    let said = Said {
        address: address.clone(),
        title: title.clone(),
        loading: loading == "1",
        progress: progress.parse::<u8>().unwrap_or(100).min(100),
        back: back == "1",
        forward: forward == "1",
    };
    let mut told = Vec::new();
    if said.address != last.address && !said.address.is_empty() {
        told.push(News::Address(said.address.clone()));
        told.push(News::Trusted(said.address.starts_with("https://")));
    }
    if said.title != last.title {
        told.push(News::Title(said.title.clone()));
    }
    if said.loading != last.loading {
        told.push(News::Loading(said.loading));
    }
    if said.progress != last.progress {
        told.push(News::Progress(said.progress));
    }
    if (said.back, said.forward) != (last.back, last.forward) {
        told.push(News::History { back: said.back, forward: said.forward });
    }
    if !app.is_empty() {
        told.push(News::App { uri: app.clone(), here: false });
    }
    *last = said;
    told.into_iter().map(|news| Event::Page { tab, news }).collect()
}

#[cfg(target_os = "android")]
pub use self::panes::Webs;

#[cfg(target_os = "android")]
mod panes {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use browser::tabs::TabId;
    use browser::{Event, Way};
    use render::Rect;

    use super::Said;
    use crate::java::Java;

    /// How often the page in front is asked what it says.
    const ASK: Duration = Duration::from_millis(250);

    /// The tabs' pages, and how they are shown.
    #[derive(Default)]
    pub struct Webs {
        pages: HashMap<TabId, Said>,
        /// The page shown, and where.
        shown: Option<TabId>,
        placed: Option<Rect>,
        asked: Option<Instant>,
    }

    impl Webs {
        /// Whether `tab` shows a web page.
        #[must_use]
        pub fn has(&self, tab: TabId) -> bool {
            self.pages.contains_key(&tab)
        }

        /// A page made for `tab`, loading `uri`.
        pub fn open(&mut self, java: &Java, tab: TabId, uri: &str) {
            java.web_open(tab.0, uri);
            self.pages.insert(tab, Said::default());
        }

        /// `tab`'s page sent to `uri`: the address the tab now shows, until
        /// the page says another (a download's stays on the page it was).
        pub fn load(&mut self, java: &Java, tab: TabId, uri: &str) {
            if let Some(said) = self.pages.get_mut(&tab) {
                java.web_load(tab.0, uri);
                uri.clone_into(&mut said.address);
            }
        }

        /// `tab`'s page sent `way`.
        pub fn go(&self, java: &Java, tab: TabId, way: Way) {
            let way = match way {
                Way::Back => 0,
                Way::Forward => 1,
                Way::Reload => 2,
                Way::Stop => 3,
            };
            if self.has(tab) {
                java.web_go(tab.0, way);
            }
        }

        pub fn zoom(&self, java: &Java, tab: TabId, percent: u16) {
            if self.has(tab) {
                java.web_zoom(tab.0, i32::from(percent));
            }
        }

        /// `tab`'s page closed, if it had one.
        pub fn close(&mut self, java: &Java, tab: TabId) {
            if self.pages.remove(&tab).is_some() {
                java.web_close(tab.0);
            }
            if self.shown == Some(tab) {
                self.shown = None;
            }
        }

        /// The page of `front` shown at `rect`, the others hidden; all of
        /// them for none.
        pub fn follow(&mut self, java: &Java, front: Option<TabId>, rect: Rect) {
            if self.placed != Some(rect) {
                java.web_place(rect);
                self.placed = Some(rect);
            }
            let shown = front.filter(|&front| self.has(front));
            if shown != self.shown {
                java.web_show(shown.map(|tab| tab.0));
                self.shown = shown;
                self.asked = None;
            }
        }

        /// When the page in front is next asked what it says.
        #[must_use]
        pub fn next(&self, front: TabId) -> Option<Instant> {
            self.has(front).then(|| self.asked.map_or_else(Instant::now, |asked| asked + ASK))
        }

        /// What the page of `front` said since last asked.
        pub fn news(&mut self, java: &Java, front: TabId) -> Vec<Event> {
            self.asked = Some(Instant::now());
            let (Some(last), Some(words)) = (self.pages.get_mut(&front), java.web_news(front.0))
            else {
                return Vec::new();
            };
            super::news(front, &words, last)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_owned()).collect()
    }

    fn page(news: News) -> Event {
        Event::Page { tab: TabId(3), news }
    }

    #[test]
    fn a_page_tells_what_changed_since_it_last_said() {
        let mut last = Said::default();
        let first =
            news(TabId(3), &words(&["https://a.uz/", "A", "1", "40", "0", "0", ""]), &mut last);
        assert_eq!(
            first,
            [
                page(News::Address("https://a.uz/".into())),
                page(News::Trusted(true)),
                page(News::Title("A".into())),
                page(News::Loading(true)),
                page(News::Progress(40)),
            ]
        );
        let then =
            news(TabId(3), &words(&["https://a.uz/", "A", "0", "100", "1", "0", ""]), &mut last);
        assert_eq!(
            then,
            [
                page(News::Loading(false)),
                page(News::Progress(100)),
                page(News::History { back: true, forward: false }),
            ]
        );
    }

    #[test]
    fn a_link_to_an_app_is_told_once_and_odd_words_tell_nothing() {
        let mut last = Said::default();
        let link = words(&["", "", "0", "0", "0", "0", "https://a.uz/x.wasm"]);
        let told = news(TabId(3), &link, &mut last);
        let app = News::App { uri: "https://a.uz/x.wasm".into(), here: false };
        assert_eq!(told, [page(app)]);
        assert_eq!(news(TabId(3), &words(&["only", "two"]), &mut last), []);
    }
}
