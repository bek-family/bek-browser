//! The apps' songs and videos, which the platform's window plays: one
//! song at a time for all the apps, as a phone's speaker plays it, and a
//! video for each app that plays one. What an app asks goes out as an
//! effect; what plays, and a video's frames, come back as events. An app
//! left — its tab closed, or gone to another page — is silenced: its song
//! stopped, if it plays it, and its video.

use std::collections::HashSet;

use super::{Effect, Event, Outcome, Window};
use crate::apps::{AudioAsk, VideoAsk};
use crate::tabs::TabId;

/// Whose app plays the song, whose play videos, and who was left.
#[derive(Debug, Default)]
pub(super) struct Media {
    /// The tab whose app asked for the song that plays.
    pub sounding: Option<TabId>,
    filming: HashSet<TabId>,
    silenced: Vec<Effect>,
}

impl Media {
    /// The app of `tab` left: its song and its video stopped.
    pub fn silence(&mut self, tab: TabId) {
        if self.sounding == Some(tab) {
            self.sounding = None;
            self.silenced.push(Effect::Audio { tab, ask: AudioAsk::Stop });
        }
        if self.filming.remove(&tab) {
            self.silenced.push(Effect::Video { tab, ask: VideoAsk::Stop });
        }
    }

    /// What leaving apps stopped, for the platform's window to stop.
    pub fn take_silenced(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.silenced)
    }
}

impl Window {
    /// What the apps asked of the sound and of their videos, each for the
    /// platform's window to play.
    pub(super) fn media_requests(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        for (tab, app) in &mut self.apps {
            let (sounds, films) = app.take_media_asks();
            for ask in sounds {
                match ask {
                    AudioAsk::Play(_) => self.media.sounding = Some(*tab),
                    AudioAsk::Stop if self.media.sounding == Some(*tab) => {
                        self.media.sounding = None;
                    }
                    _ => {}
                }
                effects.push(Effect::Audio { tab: *tab, ask });
            }
            for ask in films {
                match ask {
                    VideoAsk::Play(_) => self.media.filming.insert(*tab),
                    VideoAsk::Stop => self.media.filming.remove(tab),
                };
                effects.push(Effect::Video { tab: *tab, ask });
            }
        }
        effects
    }

    /// What the platform's window said of what plays: every app told of
    /// the song, a video's frame put in its app's picture.
    pub(super) fn media_said(&mut self, event: Event) -> Outcome {
        match event {
            Event::Audio(view) => {
                if view.playing.is_none() {
                    self.media.sounding = None;
                }
                for app in self.apps.values_mut() {
                    app.set_audio(view.clone());
                }
            }
            Event::VideoFrame { tab, width, height, rgba } => {
                if let Some(app) = self.apps.get_mut(&tab) {
                    app.put_video_frame(width, height, rgba);
                }
            }
            Event::VideoEnded(tab) => {
                self.media.filming.remove(&tab);
                if let Some(app) = self.apps.get_mut(&tab) {
                    app.video_ended();
                }
            }
            _ => {}
        }
        Outcome::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_left_is_silenced_of_its_own_song_and_video_alone() {
        let mut media = Media { sounding: Some(TabId(2)), ..Media::default() };
        media.filming.insert(TabId(3));
        media.silence(TabId(1));
        assert_eq!(media.take_silenced(), []);
        media.silence(TabId(2));
        media.silence(TabId(3));
        assert_eq!(
            media.take_silenced(),
            [
                Effect::Audio { tab: TabId(2), ask: AudioAsk::Stop },
                Effect::Video { tab: TabId(3), ask: VideoAsk::Stop }
            ]
        );
        assert_eq!(media.sounding, None);
        media.silence(TabId(2));
        assert_eq!(media.take_silenced(), [], "once");
    }
}
