//! A window's app tabs: a tab whose address is an app's component shows
//! the app, run here, where another shows a web page the platform's window
//! runs. A tab goes from one kind to the other as its address does.

use std::sync::Arc;

use apphost::Picked;
use std::time::Instant;

use render::Canvas;

use super::{Effect, Outcome, Way, Window};
use crate::address;
use crate::apps::{Ability, AppInput, AppTab, FieldKind, NOT_INSTALLED, Scratch, Waker};
use crate::tabs::TabId;

impl Window {
    /// What wakes the platform's window from another thread, for its
    /// window to send [`super::Event::Tick`]: an app's component has come,
    /// an app's fetch has its answer.
    pub fn set_waker(&mut self, waker: Waker) {
        self.profile_mut().store.set_waker(Arc::clone(&waker));
        self.profile_mut().updates.set_waker(Arc::clone(&waker));
        self.waker = waker;
    }

    /// When the tab in front, or the one whose app plays the song, wants
    /// its next frame, if one does — the start page or the settings too,
    /// while a drag let go leaves them moving: the platform's window sends
    /// [`super::Event::Tick`] then.
    #[must_use]
    pub fn next_wake(&self) -> Option<Instant> {
        let front = self.tabs.current().id;
        let woken = [Some(front), self.media.sounding];
        let frames = woken.into_iter().flatten().filter_map(|tab| self.apps.get(&tab));
        let own = if self.starts.contains(&front) {
            self.start_page.next_frame()
        } else if self.settings_tabs.contains(&front) {
            self.settings_page.next_frame()
        } else {
            None
        };
        frames.filter_map(AppTab::next_frame).chain(own).min()
    }

    /// Whether the tab `tab` shows an app.
    #[must_use]
    pub fn shows_app(&self, tab: TabId) -> bool {
        self.apps.contains_key(&tab)
    }

    /// The app tab `tab` drawn over the whole of `canvas`, `scale` of its
    /// pixels a pixel of the window's, at the tab's zoom.
    pub fn draw_app(&mut self, tab: TabId, canvas: &mut Canvas, dark: bool, scale: f32) {
        let zoom = self.tabs.all().iter().find(|shown| shown.id == tab).map(|shown| shown.zoom);
        if self.starts.contains(&tab) {
            self.start_page.draw(canvas, &mut self.fonts, dark, scale);
        } else if self.settings_tabs.contains(&tab) {
            self.settings_page.draw(canvas, &mut self.fonts, dark, scale);
        } else if let (Some(app), Some(zoom)) = (self.apps.get_mut(&tab), zoom) {
            app.draw(canvas, &mut self.app_fonts, (dark, self.language), (scale, zoom));
        }
    }

    /// The text of apps drawn `scale` times as large as their pages say,
    /// as the desktop's text is.
    pub(super) fn scale_text(&mut self, scale: f32) {
        self.app_fonts.set_text_scale(scale);
        for app in self.apps.values_mut() {
            app.touch();
        }
    }

    /// Whether the app in front has changed since it was last asked; a
    /// hidden app is not drawn.
    pub fn take_app_redraw(&mut self) -> Option<TabId> {
        let tab = self.tabs.current().id;
        let own = self.starts.contains(&tab) || self.settings_tabs.contains(&tab);
        let start = own && std::mem::take(&mut self.redraws.start);
        let changed = start || self.apps.get_mut(&tab).is_some_and(AppTab::take_redraw);
        changed.then_some(tab)
    }

    /// The page for `uri` made for `tab`: the start page, the settings, an
    /// app (one installed, by its name, or a component), or a web page.
    pub(super) fn open_page(&mut self, tab: TabId, uri: &str) -> Vec<Effect> {
        if uri == address::START {
            self.starts.insert(tab);
            self.show_start();
            return vec![Effect::OpenApp(tab)];
        }
        if uri == address::SETTINGS {
            self.settings_tabs.insert(tab);
            self.show_settings();
            self.title_settings();
            return vec![Effect::OpenApp(tab)];
        }
        if !address::is_app(uri) {
            return vec![Effect::Open { tab, uri: uri.to_owned() }];
        }
        self.open_app(tab, uri)
    }

    /// The app at `uri` (one installed, by its name, or a component) made
    /// for `tab`, whatever its address looks like: a server said it is one.
    pub(super) fn open_app(&mut self, tab: TabId, uri: &str) -> Vec<Effect> {
        let waker = Arc::clone(&self.waker);
        let profile = self.profile.borrow();
        let app = match address::installed_app(uri) {
            Some(name) => {
                if let (Some(source), Some(kept)) =
                    (profile.store.source(name), profile.store.find(name))
                {
                    AppTab::allowed(&source, Some(kept.allowed.clone()), waker)
                } else {
                    let why = self.language.text(NOT_INSTALLED).replace("{name}", name);
                    AppTab::failed(uri, &why, waker)
                }
            }
            None => AppTab::open(uri, waker),
        };
        drop(profile);
        let app = app.kept_in(self.scratch.as_ref().map(Scratch::folder));
        self.apps.insert(tab, app);
        vec![Effect::OpenApp(tab)]
    }

    /// Whether `tab` shows a page the window draws: an app's, the start
    /// page, or the settings.
    pub(super) fn native(&self, tab: TabId) -> bool {
        self.apps.contains_key(&tab) || self.starts.contains(&tab) || self.shows_settings(tab)
    }

    /// `tab` sent to `uri`: a web page goes there; a tab changing kind
    /// has its page made again, of the other kind.
    pub(super) fn load_in(&mut self, tab: TabId, uri: &str) -> Vec<Effect> {
        let is_app = address::is_app(uri) || uri == address::START || uri == address::SETTINGS;
        let was_app = self.native(tab);
        if !was_app && !is_app {
            return vec![Effect::Load { tab, uri: uri.to_owned() }];
        }
        self.forget_page(tab);
        let mut effects = if was_app && is_app { Vec::new() } else { vec![Effect::Close(tab)] };
        let opened = self.open_page(tab, uri);
        if !(was_app && is_app) {
            effects.extend(opened);
        }
        effects.push(Effect::Show(tab));
        effects
    }

    /// The app in front sent `way`: Back to its page, Reload starting it
    /// again. Whether the app took it; Back it does not take, and Forward,
    /// go to the addresses the tab showed.
    pub(super) fn go_app(&mut self, way: Way) -> bool {
        let tab = self.tabs.current().id;
        let Some(app) = self.apps.get_mut(&tab) else {
            return false;
        };
        match way {
            Way::Back => app.back(),
            Way::Reload => {
                *app = app.reloaded();
                true
            }
            Way::Forward | Way::Stop => false,
        }
    }

    /// What the menu of the text field in focus in `tab`'s app may offer;
    /// none, with no text field in focus there.
    pub fn app_abilities(&mut self, tab: TabId) -> Option<Vec<Ability>> {
        self.apps.get_mut(&tab)?.abilities()
    }

    /// What the text field in focus in `tab`'s app takes; none, with no
    /// text field in focus there: a phone's keyboard shows for one.
    pub fn app_field(&mut self, tab: TabId) -> Option<FieldKind> {
        self.apps.get_mut(&tab)?.field_kind()
    }

    /// Whether the pointer is over a text field of `tab`'s app.
    pub fn app_over_text(&mut self, tab: TabId) -> bool {
        self.apps.get_mut(&tab).is_some_and(AppTab::over_text)
    }

    /// What a person did to the app in `tab`.
    pub(super) fn app_input(&mut self, tab: TabId, input: AppInput) -> Outcome {
        if self.starts.contains(&tab) {
            return self.start_input(tab, &input);
        }
        if self.shows_settings(tab) {
            return self.settings_input(&input);
        }
        let Some(app) = self.apps.get_mut(&tab) else {
            return Outcome::default();
        };
        app.input(input, &mut self.app_fonts);
        let mut effects = self.open_requests();
        effects.extend(self.pick_requests());
        effects.extend(self.media_requests());
        effects.extend(self.copies());
        Outcome::taken(effects)
    }

    /// What the apps copied, each for the platform's window to put on the
    /// clipboard.
    fn copies(&mut self) -> Vec<Effect> {
        let copied = self.apps.values_mut().filter_map(AppTab::take_copied);
        copied
            .map(
                |(text, secret)| if secret { Effect::CopySecret(text) } else { Effect::Copy(text) },
            )
            .collect()
    }

    /// What became of the picker the app in `tab` asked for, for it to
    /// read at its next update.
    pub(super) fn picked(&mut self, tab: TabId, id: u32, picked: Picked) -> Outcome {
        if let Some(app) = self.apps.get_mut(&tab) {
            app.answer_pick(id, picked);
        }
        Outcome::taken(Vec::new())
    }

    /// The file pickers apps asked for, each for the platform's window to
    /// show.
    fn pick_requests(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        for (tab, app) in &mut self.apps {
            effects.extend(
                app.take_pick_asks().into_iter().map(|ask| Effect::Pick { tab: *tab, ask }),
            );
        }
        effects
    }

    /// `tab`'s page of the window's own forgotten: it shows another, or
    /// it closed.
    pub(super) fn forget_page(&mut self, tab: TabId) {
        if self.apps.contains_key(&tab) {
            self.media.silence(tab);
        }
        self.apps.remove(&tab);
        self.starts.remove(&tab);
        self.settings_tabs.remove(&tab);
    }

    /// The tabs whose address turned out to be a web page's, not an app's,
    /// made to show the page.
    fn pages_instead(&mut self) -> Vec<Effect> {
        let pages: Vec<TabId> =
            self.apps.iter().filter(|(_, app)| app.is_page()).map(|(tab, _)| *tab).collect();
        let front = self.tabs.current().id;
        let mut effects = Vec::new();
        for tab in pages {
            let Some(app) = self.apps.remove(&tab) else {
                continue;
            };
            let uri = app.uri().to_owned();
            effects.extend([Effect::Close(tab), Effect::Open { tab, uri }, Effect::Show(tab)]);
            if tab == front {
                effects.push(Effect::FocusPage(tab));
            }
        }
        effects
    }

    /// The apps woken: a component come is started, the app in front
    /// answers what it has to; their titles kept on their tabs. An address
    /// that was a web page's shows it.
    pub(super) fn tick(&mut self) -> Outcome {
        let polled = self.profile_mut().store.poll();
        let checked = self.profile_mut().updates.poll();
        if polled || checked {
            self.profile_mut().changed();
        }
        let front = self.tabs.current().id;
        let now = Instant::now();
        if self.starts.contains(&front) {
            self.redraws.start |= self.start_page.fling(now);
        } else if self.settings_tabs.contains(&front) {
            self.redraws.start |= self.settings_page.fling(now);
        }
        for (tab, app) in &mut self.apps {
            let started = app.poll();
            // The app that plays the song follows it from behind too.
            if (*tab == front || self.media.sounding == Some(*tab)) && !started {
                app.tick(now);
            }
        }
        let titled: Vec<(TabId, String)> = self
            .apps
            .iter()
            .filter_map(|(tab, app)| Some((*tab, app.title()?.to_owned())))
            .collect();
        for (id, title) in titled {
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.title = title;
            }
        }
        let mut effects = self.pages_instead();
        effects.extend(self.open_requests());
        effects.extend(self.pick_requests());
        effects.extend(self.media_requests());
        effects.extend(self.copies());
        Outcome::taken(effects)
    }

    /// The addresses apps asked to open, each in a tab after its app's.
    fn open_requests(&mut self) -> Vec<Effect> {
        let asked: Vec<(TabId, String)> = self
            .apps
            .iter_mut()
            .filter_map(|(tab, app)| Some((*tab, app.take_open_request()?)))
            .collect();
        let mut effects = Vec::new();
        for (opener, text) in asked {
            if let Some(uri) = address::resolve_searching(&text, self.exists, self.search()) {
                let tab = self.tabs.open_after(opener, &uri, true);
                effects.extend(self.open_page(tab, &uri));
                effects.extend([Effect::Show(tab), Effect::FocusPage(tab)]);
            }
        }
        effects
    }
}
