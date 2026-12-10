//! The song the apps play, one at a time for all of them, as on the
//! desktop: played by the system's `MediaPlayer` (`Sound.java`) from a file
//! of the shared files, what plays told to the apps four times a second
//! while it does, and once when it ends.

use std::time::{Duration, Instant};

use browser::apps::{AudioAsk, AudioView, shared_file};

use crate::java::Java;

/// How often what plays is told while it plays.
const TELL: Duration = Duration::from_millis(250);

/// `Sound.java`'s ways of steering what plays.
const STOP: i32 = 0;
const PAUSE: i32 = 1;
const RESUME: i32 = 2;
const SEEK: i32 = 3;
/// What `Sound.java` says of what plays: nothing, or paused (else playing).
const NOTHING: i32 = 0;
const PAUSED: i32 = 1;

/// What plays, as the apps name it, and when it was last told.
#[derive(Debug, Default)]
pub struct Media {
    playing: Option<String>,
    told: Option<Instant>,
}

impl Media {
    /// What an app asked of the sound, done: what plays now.
    pub fn ask(&mut self, java: &Java, ask: AudioAsk) -> AudioView {
        match ask {
            AudioAsk::Play(path) => {
                java.play(&shared_file(&path).to_string_lossy());
                self.playing = Some(path);
            }
            AudioAsk::Stop => java.steer(STOP, 0),
            AudioAsk::Pause => java.steer(PAUSE, 0),
            AudioAsk::Resume => java.steer(RESUME, 0),
            AudioAsk::Seek(ms) => java.steer(SEEK, i32::try_from(ms).unwrap_or(i32::MAX)),
        }
        self.hear(java)
    }

    /// What plays now, as the player says; nothing once it ended.
    pub fn hear(&mut self, java: &Java) -> AudioView {
        self.told = Some(Instant::now());
        let [state, position, duration] = java.heard().unwrap_or_default();
        let ms = |value: i32| u32::try_from(value).unwrap_or(0);
        if state == NOTHING {
            self.playing = None;
            return AudioView::default();
        }
        AudioView {
            playing: self.playing.clone(),
            paused: state == PAUSED,
            position_ms: ms(position),
            duration_ms: ms(duration),
        }
    }

    /// When what plays is next told; never while nothing does.
    #[must_use]
    pub fn next(&self) -> Option<Instant> {
        self.playing.as_ref()?;
        Some(self.told.map_or_else(Instant::now, |told| told + TELL))
    }
}
