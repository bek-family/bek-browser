//! How long the frames take, said in the log once a second while they
//! come, for a developer: `adb shell setprop log.tag.bek-frames DEBUG`, the
//! program brought to the front again, then `adb logcat -s bek-frames`.

use std::fmt;
use std::time::{Duration, Instant};

/// The tag the log says the frames' times under, and that turns them on.
pub const TAG: &str = "bek-frames";
/// How often what was measured is said.
const SAID: Duration = Duration::from_secs(1);
/// A gap between two frames longer than this is a pause, not a slow frame.
const PAUSE: Duration = Duration::from_millis(250);

/// A part of making a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The page drawn by the core.
    Draw,
    /// The frame made of its parts, where it is.
    Compose,
    /// What changed sent to the graphics processor, or the frame copied.
    Copy,
    /// The frame put together there, and the display waited for to take it.
    Post,
}

/// Times measured: how many, all told, and the longest.
#[derive(Clone, Copy, Debug, Default)]
struct Spent {
    count: u32,
    total: Duration,
    longest: Duration,
}

impl Spent {
    fn add(&mut self, time: Duration) {
        self.count += 1;
        self.total += time;
        self.longest = self.longest.max(time);
    }
}

impl fmt::Display for Spent {
    /// Its mean and its longest, in milliseconds: `3.1/5.0`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let mean = ms(self.total) / f64::from(self.count.max(1));
        write!(f, "{mean:.1}/{:.1}", ms(self.longest))
    }
}

/// The frames shown since they were last told of.
#[derive(Debug, Default)]
pub struct Timing {
    on: bool,
    parts: [Spent; 4],
    gaps: Spent,
    last: Option<Instant>,
    begun: Option<Instant>,
}

impl Timing {
    pub fn set(&mut self, on: bool) {
        *self = Self { on, ..Self::default() };
    }

    /// `part` of a frame, begun at `begun`, is done.
    pub fn done(&mut self, part: Part, begun: Instant) {
        if self.on {
            self.parts[part as usize].add(begun.elapsed());
        }
    }

    /// A frame was shown at `now`: what to say in the log, once a second.
    pub fn shown(&mut self, now: Instant) -> Option<String> {
        if !self.on {
            return None;
        }
        let gap = self.last.replace(now).map(|last| now.duration_since(last));
        let begun = *self.begun.get_or_insert(now);
        match gap {
            Some(gap) if gap < PAUSE => self.gaps.add(gap),
            _ => return None,
        }
        if now.duration_since(begun) < SAID {
            return None;
        }
        let said = self.to_string();
        *self = Self { on: true, last: Some(now), ..Self::default() };
        Some(said)
    }
}

impl fmt::Display for Timing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rate = f64::from(self.gaps.count) / self.gaps.total.as_secs_f64().max(f64::EPSILON);
        let [draw, compose, copy, post] = self.parts;
        write!(f, "{rate:.0} fps, ms mean/longest: frame {}, draw {draw}", self.gaps)?;
        write!(f, ", compose {compose}, copy {copy}, post {post}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_told_of_once_a_second_and_a_pause_is_no_slow_frame() {
        let (mut timing, start) = (Timing::default(), Instant::now());
        assert_eq!(timing.shown(start), None, "off");
        timing.set(true);
        let frame = Duration::from_millis(10);
        let said: Vec<String> =
            (0..=100).filter_map(|number| timing.shown(start + frame * number)).collect();
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("100 fps, ms mean/longest: frame 10.0/10.0"), "{}", said[0]);
        assert_eq!(timing.shown(start + Duration::from_secs(9)), None, "after a pause");
    }
}
