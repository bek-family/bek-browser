//! How fast frames come: whether something on the screen moves — a page
//! scrolled, or moving on — so that the display is asked for its highest
//! rate, and sets the pace of the frames itself.

use std::time::{Duration, Instant};

/// Frames less than this apart are something moving.
const MOVING: Duration = Duration::from_millis(100);
/// How long after the last of them the display keeps its highest rate: a
/// finger often scrolls again.
const HURRIED: Duration = Duration::from_secs(1);
/// A wake this soon while something moves is its next frame: a 60 Hz
/// display's, and a little.
const SOON: Duration = Duration::from_millis(17);

/// The frames' pace.
#[derive(Debug, Default)]
pub struct Pace {
    /// When a frame was last shown.
    shown: Option<Instant>,
    /// Whether it was soon after the one before.
    moving: bool,
    /// When that was last so, while the display is asked to hurry.
    hurried: Option<Instant>,
}

impl Pace {
    /// The loop went round at `now`, and showed a frame or not: what to ask
    /// the display now, if anything — to hurry, or no longer.
    pub fn went_round(&mut self, shown: bool, now: Instant) -> Option<bool> {
        self.moving = shown && self.shown.is_some_and(|last| now.duration_since(last) < MOVING);
        if shown {
            self.shown = Some(now);
        }
        if self.moving {
            return self.hurried.replace(now).is_none().then_some(true);
        }
        let over = self.hurried.take_if(|last| now.duration_since(*last) >= HURRIED);
        over.map(|_| false)
    }

    /// How long the loop sleeps at `now`, which has nothing to do for
    /// `sleep`. Not at all when a page moves on: the display sets its pace,
    /// each frame waiting for it to take one before, and not a timer, which
    /// would miss some of the display's.
    #[must_use]
    pub fn sleep(&self, sleep: Option<Duration>, now: Instant) -> Option<Duration> {
        if self.moving && sleep.is_some_and(|sleep| sleep <= SOON) {
            return Some(Duration::ZERO);
        }
        let calm = self.hurried.map(|last| (last + HURRIED).saturating_duration_since(now));
        sleep.into_iter().chain(calm).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_close_together_hurry_the_display_until_they_stop_for_a_while() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        let at = |ms: u64| start + Duration::from_millis(ms);
        assert_eq!(pace.went_round(true, at(0)), None, "one frame is no movement");
        assert_eq!(pace.went_round(true, at(8)), Some(true));
        assert_eq!(pace.went_round(true, at(16)), None, "asked already");
        assert_eq!(pace.went_round(false, at(500)), None, "a finger may scroll again");
        assert_eq!(pace.sleep(None, at(500)), Some(Duration::from_millis(516)));
        assert_eq!(pace.went_round(false, at(1016)), Some(false));
        assert_eq!(pace.sleep(None, at(1016)), None);
    }

    #[test]
    fn a_page_moving_on_waits_for_the_display_and_a_blinking_caret_for_its_time() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        let soon = Some(Duration::from_millis(8));
        pace.went_round(true, start);
        assert_eq!(pace.sleep(soon, start), soon);
        pace.went_round(true, start + Duration::from_millis(8));
        assert_eq!(pace.sleep(soon, start), Some(Duration::ZERO));
        pace.went_round(false, start + Duration::from_millis(9));
        assert_eq!(pace.sleep(soon, start), soon, "nothing was shown: no spinning");
    }
}
