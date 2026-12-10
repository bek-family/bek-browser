//! An app alone, opened from its icon on the phone's home screen: shown in
//! place of the browser with nothing of the browser's — its page from the
//! status bar down, Back its own and then the home screen's. The browser
//! stays behind it as it was, and comes back when its own icon is tapped.
//! The app is the core's `AppWindow`, as the desktop's `--app` windows
//! are; a touch, a key or a field's menu for it go as if to a tab no
//! browser window makes, [`OWN`], and are handed to it.

use std::sync::Arc;

use browser::Event;
use browser::app_window::AppWindow;
use browser::apps::VideoAsk;
use browser::tabs::TabId;

use super::{Shell, Stale};

/// The app alone, as the touches, keys and pickers meant for it name it.
pub(super) const OWN: TabId = TabId(u64::MAX);

/// The app alone: its window, what its icon names, and whether the
/// phone's recent apps have been told its title.
pub(super) struct Own {
    pub(super) window: AppWindow,
    target: String,
    titled: bool,
}

impl Shell {
    /// What the activity was started for since last asked, done: the app
    /// an icon names shown alone, or the browser itself shown again.
    pub(super) fn launched(&mut self) {
        let Some(launch) = self.java.take_launch() else {
            return;
        };
        if launch.is_empty() {
            if self.own.take().is_some() {
                self.java.task_label("");
                self.stale = Stale::ALL;
            }
            return;
        }
        if self.own.as_ref().is_none_or(|own| own.target != launch) {
            self.open_own(&launch);
        }
    }

    /// The app `target` names shown alone, the browser's popup and field
    /// put away.
    fn open_own(&mut self, target: &str) {
        if self.screen.popup.is_some() {
            self.screen.close_popup();
            self.send(Event::PopupClosed);
        }
        if self.core.editing().is_some() {
            self.send(Event::Blurred);
        }
        let blurred = self.finger.blur();
        self.send_all(blurred);
        let waker = self.app.create_waker();
        let window = AppWindow::open(target, Arc::new(move || waker.wake()));
        self.own = Some(Own { window, target: target.to_owned(), titled: false });
        self.stale = Stale::ALL;
    }

    /// `event` given to the app alone when it is for it; any other handed
    /// back, for the browser. What plays is told to both.
    pub(super) fn own_event(&mut self, event: Event) -> Option<Event> {
        let Some(own) = self.own.as_mut() else {
            return Some(event);
        };
        match event {
            Event::App { tab: OWN, input } => {
                let opened = own.window.input(input);
                self.own_asks(opened);
                None
            }
            Event::Picked { tab: OWN, id, picked } => {
                own.window.answer_pick(id, picked);
                None
            }
            Event::VideoEnded(OWN) => {
                own.window.video_ended();
                None
            }
            Event::Audio(view) => {
                own.window.set_audio(view.clone());
                Some(Event::Audio(view))
            }
            other => Some(other),
        }
    }

    /// The app alone woken: its component come, its answers in.
    pub(super) fn own_tick(&mut self) {
        let Some(own) = self.own.as_mut() else {
            return;
        };
        let opened = own.window.tick();
        self.own_asks(opened);
    }

    /// What the app alone asked of the phone since: what it copied, its
    /// pickers, its song (a video, the phone plays none yet, ends at once);
    /// and the addresses it asked to open, which the browser opens, shown
    /// again.
    fn own_asks(&mut self, opened: Vec<String>) {
        let Some(own) = self.own.as_mut() else {
            return;
        };
        let copied = own.window.take_copied();
        let picks = own.window.take_pick_asks();
        let (songs, videos) = own.window.take_media_asks();
        if videos.iter().any(|ask| matches!(ask, VideoAsk::Play(_))) {
            own.window.video_ended();
        }
        if let Some((text, secret)) = copied {
            self.java.copy(&text, secret);
        }
        for ask in picks {
            self.pick(OWN, ask);
        }
        for ask in songs {
            let view = self.media.ask(&self.java, ask);
            self.queue.push_back(Event::Audio(view));
        }
        if !opened.is_empty() {
            self.own = None;
            self.java.task_label("");
            self.stale = Stale::ALL;
            self.queue.push_back(Event::Open(opened));
        }
    }

    /// The phone's Back for the app alone: whether its page took it.
    pub(super) fn own_back(&mut self) -> bool {
        self.own.as_mut().is_some_and(|own| own.window.back())
    }

    /// The app alone drawn where the page is, when it changed; the phone's
    /// recent apps told its title once it has one.
    pub(super) fn follow_own(&mut self) {
        // Looked at each time round, not only when woken: Android may fold
        // a wake into another event, and the app would wait for one that
        // came.
        self.own_tick();
        let Some(own) = self.own.as_mut() else {
            return;
        };
        if own.window.take_redraw() || self.stale.page {
            self.screen.draw_own(&mut own.window, self.dark);
            self.stale.page = false;
        }
        if !own.titled
            && let Some(title) = own.window.title()
        {
            own.titled = true;
            self.java.task_label(title);
        }
    }
}
