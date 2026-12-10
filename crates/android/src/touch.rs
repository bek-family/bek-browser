//! A finger on the screen, as the core hears it: a press, its moves and
//! its release on the part it went down on — the bar, the open popup, or
//! the page the browser draws — at places in the browser's pixels; then
//! its leaving, since a finger hovers over nothing once lifted. A quick
//! second tap where the first was is a double click (a word selected in a
//! field). A finger held still on the page or the bar is a long press: on
//! the page its press is given up, nothing tapped, and the field under it
//! asked for its menu, which the platform then shows. A touch outside a
//! popup that takes the keyboard closes it, and goes no further.

use std::time::{Duration, Instant};

use browser::Event;
use browser::apps::AppInput;
use browser::input::{Button, Modifiers, Pointer};
use browser::tabs::TabId;
use render::Rect;

use crate::layout::{Layout, Part};

/// How soon a second tap must come to be a double one.
const DOUBLE_TAP: Duration = Duration::from_millis(300);
/// How near the first a second tap must be to be a double one, in the
/// browser's pixels: a fingertip.
const DOUBLE_TAP_SLOP: f32 = 24.0;
/// How long a finger held still is a long press, as on Android.
const LONG_PRESS: Duration = Duration::from_millis(500);
/// How far a finger may tremble and still be held still, in the browser's
/// pixels.
const STILL_SLOP: f32 = 8.0;

/// What a finger did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Down,
    Move,
    Up,
    /// The system took the touch over (a gesture of its own).
    Cancel,
}

/// What a touch lands on: the screen as laid out, the popup open (where it
/// is, and whether it takes the keyboard), the tab whose page the browser
/// draws in front, and whether a field of the bar has the keyboard.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub layout: Layout,
    pub popup: Option<(Rect, bool)>,
    pub page: Option<TabId>,
    pub bar_typing: bool,
}

/// The finger on the screen, and the tap before.
#[derive(Debug, Default)]
pub struct Finger {
    held: Option<Held>,
    /// When and where the last tap went down, and how many came in a row.
    last: Option<(Instant, (f32, f32), u32)>,
    /// The page that has the keyboard: told when it is given it.
    focused: Option<TabId>,
}

/// A finger down: the part it went down on (the page's tab for the page),
/// where and when, whether it has stayed still, and whether it has made a
/// long press.
#[derive(Clone, Copy, Debug)]
struct Held {
    part: Part,
    tab: Option<TabId>,
    place: (f32, f32),
    since: Instant,
    still: bool,
    long: bool,
}

/// A long press: on what, and where on the screen and on the part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongPress {
    pub part: Part,
    pub tab: Option<TabId>,
    pub at: (f32, f32),
}

impl Finger {
    /// When the finger down becomes a long press, if it stays still: on
    /// the page the browser draws, or the bar.
    #[must_use]
    pub fn long_press_due(&self) -> Option<Instant> {
        let held = self.held.filter(|held| held.still && !held.long)?;
        let pressable = held.part == Part::Bar || held.tab.is_some();
        pressable.then_some(held.since + LONG_PRESS)
    }

    /// The finger down made a long press, if it is time: what the core is
    /// told (on the page, its press given up and the field under it asked
    /// for its menu), and the press.
    pub fn long_press(&mut self, now: Instant, scene: &Scene) -> Option<(Vec<Event>, LongPress)> {
        if self.long_press_due().is_none_or(|due| now < due) {
            return None;
        }
        let held = self.held.as_mut()?;
        held.long = true;
        let rect = if held.part == Part::Bar { scene.layout.bar() } else { scene.layout.page() };
        let at = (
            rect.x + held.place.0 * scene.layout.scale,
            rect.y + held.place.1 * scene.layout.scale,
        );
        let events = match held.tab {
            Some(tab) if held.part == Part::Page => vec![
                Event::App { tab, input: AppInput::Cancel },
                Event::App { tab, input: AppInput::Menu { at: held.place } },
            ],
            _ => Vec::new(),
        };
        Some((events, LongPress { part: held.part, tab: held.tab, at }))
    }

    /// What `motion` at `at` (a place on the screen) tells the core.
    pub fn touch(
        &mut self,
        motion: Motion,
        at: (f32, f32),
        now: Instant,
        scene: &Scene,
    ) -> Vec<Event> {
        let layout = &scene.layout;
        match motion {
            Motion::Down => self.down(at, now, scene),
            Motion::Move | Motion::Up | Motion::Cancel => {
                let Some(held) = self.held.as_mut() else {
                    return Vec::new();
                };
                let rect = match held.part {
                    Part::Bar => layout.bar(),
                    Part::Page => layout.page(),
                    Part::Popup => scene.popup.map_or_else(|| layout.bar(), |(rect, _)| rect),
                };
                let at = layout.within(rect, at);
                let (dx, dy) = (at.0 - held.place.0, at.1 - held.place.1);
                held.still &= dx.hypot(dy) <= STILL_SLOP;
                let held = *held;
                if motion != Motion::Move {
                    self.held = None;
                }
                // A long press on the page gave its press up: its lifting
                // only leaves.
                let motion = if held.long && held.tab.is_some() { Motion::Cancel } else { motion };
                moved(held.part, held.tab, motion, at)
            }
        }
    }

    /// The page with the keyboard has lost it: the bar took it, or the
    /// browser went behind another app. Told to the page, if one had it.
    pub fn blur(&mut self) -> Vec<Event> {
        let tab = self.focused.take();
        tab.map(|tab| Event::App { tab, input: AppInput::Focus(false) }).into_iter().collect()
    }

    fn down(&mut self, at: (f32, f32), now: Instant, scene: &Scene) -> Vec<Event> {
        let mut events = Vec::new();
        let popup = scene.popup.map(|(rect, _)| rect);
        let found = scene.layout.part_at(at, popup);
        let grabbing = scene.popup.is_some_and(|(_, grabs)| grabs);
        if grabbing && !matches!(found, Some((Part::Popup, _))) {
            return vec![Event::PopupClosed];
        }
        let Some((part, place)) = found else {
            return events;
        };
        if scene.bar_typing && part == Part::Page {
            events.push(Event::Blurred);
        }
        let tab = scene.page.filter(|_| part == Part::Page);
        if part == Part::Bar {
            events.extend(self.blur());
        } else if let Some(tab) = tab
            && self.focused.replace(tab) != Some(tab)
        {
            events.push(Event::App { tab, input: AppInput::Focus(true) });
        }
        if part == Part::Page && tab.is_none() {
            return events;
        }
        let count = self.count(place, now);
        self.held = Some(Held { part, tab, place, since: now, still: true, long: false });
        events.push(pressed(part, tab, place, count));
        events
    }

    /// How many taps in a row this one is, at `place`.
    fn count(&mut self, place: (f32, f32), now: Instant) -> u32 {
        let count = match self.last {
            Some((when, there, count))
                if now.duration_since(when) <= DOUBLE_TAP
                    && (place.0 - there.0).hypot(place.1 - there.1) <= DOUBLE_TAP_SLOP =>
            {
                count + 1
            }
            _ => 1,
        };
        self.last = Some((now, place, count));
        count
    }
}

/// A press on `part`, the `count`th in a row.
fn pressed(part: Part, tab: Option<TabId>, at: (f32, f32), count: u32) -> Event {
    let action = Pointer::Press { button: Button::Primary, clicks: count };
    match (part, tab) {
        (Part::Page, Some(tab)) => {
            Event::App { tab, input: AppInput::Press { at, count, shift: false } }
        }
        (Part::Popup, _) => Event::PopupPointer { action, at },
        _ => Event::Pointer { action, at, modifiers: Modifiers::NONE },
    }
}

/// A held finger moved, lifted or taken over, on `part`; once it is
/// gone, its leaving.
fn moved(part: Part, tab: Option<TabId>, motion: Motion, at: (f32, f32)) -> Vec<Event> {
    let release = Pointer::Release { button: Button::Primary };
    let (action, input) = match motion {
        Motion::Move => (Pointer::Move, AppInput::Move { at }),
        Motion::Up => (release, AppInput::Release { at }),
        Motion::Down | Motion::Cancel => (Pointer::Leave, AppInput::Leave),
    };
    let event = |action, input| match (part, tab) {
        (Part::Page, Some(tab)) => Event::App { tab, input },
        (Part::Popup, _) => Event::PopupPointer { action, at },
        _ => Event::Pointer { action, at, modifiers: Modifiers::NONE },
    };
    let mut events = vec![event(action, input)];
    if motion == Motion::Up {
        events.push(event(Pointer::Leave, AppInput::Leave));
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Insets;

    fn scene() -> Scene {
        let insets = Insets { left: 0.0, top: 100.0, right: 0.0, bottom: 100.0 };
        let layout = Layout { width: 1000.0, height: 2000.0, scale: 2.0, insets, bar: 50.0 };
        Scene { layout, popup: None, page: Some(TabId(1)), bar_typing: false }
    }

    fn app(input: AppInput) -> Event {
        Event::App { tab: TabId(1), input }
    }

    #[test]
    fn a_tap_on_the_page_gives_it_the_keyboard_presses_releases_and_leaves() {
        let (mut finger, now, scene) = (Finger::default(), Instant::now(), scene());
        let down = finger.touch(Motion::Down, (100.0, 300.0), now, &scene);
        let press = AppInput::Press { at: (50.0, 50.0), count: 1, shift: false };
        assert_eq!(down, [app(AppInput::Focus(true)), app(press)]);
        let moved = finger.touch(Motion::Move, (100.0, 320.0), now, &scene);
        assert_eq!(moved, [app(AppInput::Move { at: (50.0, 60.0) })]);
        let up = finger.touch(Motion::Up, (100.0, 320.0), now, &scene);
        assert_eq!(up, [app(AppInput::Release { at: (50.0, 60.0) }), app(AppInput::Leave)]);
        assert_eq!(finger.touch(Motion::Move, (0.0, 0.0), now, &scene), [], "nothing held");
        assert_eq!(finger.blur(), [app(AppInput::Focus(false))]);
    }

    #[test]
    fn a_quick_second_tap_in_the_same_place_is_a_double_one() {
        let (mut finger, now, scene) = (Finger::default(), Instant::now(), scene());
        finger.touch(Motion::Down, (100.0, 300.0), now, &scene);
        finger.touch(Motion::Up, (100.0, 300.0), now, &scene);
        let again = finger.touch(Motion::Down, (110.0, 300.0), now + DOUBLE_TAP / 2, &scene);
        let press = AppInput::Press { at: (55.0, 50.0), count: 2, shift: false };
        assert_eq!(again, [app(press)], "the page already has the keyboard");
        let later = now + DOUBLE_TAP * 4;
        let single = finger.touch(Motion::Down, (110.0, 300.0), later, &scene);
        assert!(matches!(single[..], [Event::App { input: AppInput::Press { count: 1, .. }, .. }]));
    }

    #[test]
    fn the_bar_is_pressed_with_the_mouses_first_button_and_takes_the_keyboard() {
        let (mut finger, now, scene) = (Finger::default(), Instant::now(), scene());
        finger.touch(Motion::Down, (10.0, 300.0), now, &scene);
        finger.touch(Motion::Up, (10.0, 300.0), now, &scene);
        let down = finger.touch(Motion::Down, (20.0, 120.0), now + DOUBLE_TAP * 2, &scene);
        let action = Pointer::Press { button: Button::Primary, clicks: 1 };
        let press = Event::Pointer { action, at: (10.0, 10.0), modifiers: Modifiers::NONE };
        assert_eq!(down, [app(AppInput::Focus(false)), press]);
        let cancel = finger.touch(Motion::Cancel, (20.0, 120.0), now, &scene);
        let leave =
            Event::Pointer { action: Pointer::Leave, at: (10.0, 10.0), modifiers: Modifiers::NONE };
        assert_eq!(cancel, [leave]);
    }

    #[test]
    fn a_touch_outside_a_menu_closes_it_and_one_on_it_presses_it() {
        let (mut finger, now, mut scene) = (Finger::default(), Instant::now(), scene());
        scene.popup = Some((Rect::new(500.0, 200.0, 400.0, 400.0), true));
        assert_eq!(finger.touch(Motion::Down, (100.0, 900.0), now, &scene), [Event::PopupClosed]);
        assert_eq!(finger.touch(Motion::Up, (100.0, 900.0), now, &scene), []);
        let down = finger.touch(Motion::Down, (520.0, 220.0), now, &scene);
        let action = Pointer::Press { button: Button::Primary, clicks: 1 };
        assert_eq!(down, [Event::PopupPointer { action, at: (10.0, 10.0) }]);
    }

    #[test]
    fn a_finger_held_still_on_the_page_gives_its_press_up_and_asks_for_the_menu() {
        let (mut finger, now, scene) = (Finger::default(), Instant::now(), scene());
        finger.touch(Motion::Down, (100.0, 300.0), now, &scene);
        assert_eq!(finger.long_press_due(), Some(now + LONG_PRESS));
        assert!(finger.long_press(now + LONG_PRESS / 2, &scene).is_none(), "not yet");
        finger.touch(Motion::Move, (104.0, 302.0), now, &scene);
        let (events, press) = finger.long_press(now + LONG_PRESS, &scene).unwrap();
        let menu = AppInput::Menu { at: (50.0, 50.0) };
        assert_eq!(events, [app(AppInput::Cancel), app(menu)]);
        assert_eq!(press, LongPress { part: Part::Page, tab: Some(TabId(1)), at: (100.0, 300.0) });
        assert_eq!(finger.long_press_due(), None, "once");
        let up = finger.touch(Motion::Up, (104.0, 302.0), now, &scene);
        assert_eq!(up, [app(AppInput::Leave)], "no tap after it");
    }

    #[test]
    fn a_finger_that_moved_is_no_long_press() {
        let (mut finger, now, scene) = (Finger::default(), Instant::now(), scene());
        finger.touch(Motion::Down, (100.0, 300.0), now, &scene);
        finger.touch(Motion::Move, (100.0, 340.0), now, &scene);
        assert_eq!(finger.long_press_due(), None);
        assert!(finger.long_press(now + LONG_PRESS * 2, &scene).is_none());
    }

    #[test]
    fn a_tap_on_the_page_while_the_address_is_typed_ends_the_typing() {
        let (mut finger, now, mut scene) = (Finger::default(), Instant::now(), scene());
        scene.bar_typing = true;
        scene.page = None;
        assert_eq!(finger.touch(Motion::Down, (100.0, 900.0), now, &scene), [Event::Blurred]);
    }
}
