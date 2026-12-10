//! The phone's own keyboard, as a field here hears it. GameActivity hands
//! over the whole of the text the keyboard edits at each change — the word
//! it is composing too, with its predictions and corrections — where a
//! field wants what was typed and what was erased. Each change is told as
//! the characters erased back to where the old text and the new part, then
//! what the new one has after that; a line break as Enter.
//!
//! The keyboard's text is cleared when a field is taken or its caret
//! moves, never while typing: clearing it restarts the keyboard, which
//! loses its predictions. The clearing is done on Java's thread, a moment
//! later: until then, a change that still shows the old text is the
//! keyboard's from before, not typing.

use std::time::{Duration, Instant};

/// How long the keyboard may take to show its text cleared.
const CLEARING: Duration = Duration::from_millis(500);

/// What the keyboard did to the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// The character before the caret erased.
    Erase,
    Text(String),
    /// A line begun.
    Enter,
}

/// The keyboard's text, as the field has it.
#[derive(Debug, Default)]
pub struct Typing {
    text: String,
    /// The text cleared, and when, until the keyboard shows it cleared.
    stale: Option<(String, Instant)>,
}

impl Typing {
    /// The keyboard's text is now `text`: what that did to the field.
    pub fn change(&mut self, text: &str, now: Instant) -> Vec<Typed> {
        if let Some((stale, since)) = &self.stale {
            let fresh = now.duration_since(*since) > CLEARING;
            if text == stale && !fresh {
                return Vec::new();
            }
            self.stale = None;
        }
        let same = self.text.chars().zip(text.chars()).take_while(|(a, b)| a == b).count();
        let erased = self.text.chars().count() - same;
        let added: String = text.chars().skip(same).collect();
        text.clone_into(&mut self.text);
        let mut typed = vec![Typed::Erase; erased];
        for (place, line) in added.split('\n').enumerate() {
            if place > 0 {
                typed.push(Typed::Enter);
            }
            if !line.is_empty() {
                typed.push(Typed::Text(line.to_owned()));
            }
        }
        typed
    }

    /// The keyboard's text forgotten: a field taken, or its caret moved.
    /// Whether it had any, which the keyboard must then be told to clear.
    pub fn clear(&mut self, now: Instant) -> bool {
        if self.text.is_empty() {
            return false;
        }
        self.stale = Some((std::mem::take(&mut self.text), now));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Typed {
        Typed::Text(text.to_owned())
    }

    #[test]
    fn a_word_composed_then_corrected_is_typed_erased_and_typed_again() {
        let (mut typing, now) = (Typing::default(), Instant::now());
        assert_eq!(typing.change("t", now), [text("t")]);
        assert_eq!(typing.change("teh", now), [text("eh")]);
        assert_eq!(typing.change("the ", now), [Typed::Erase, Typed::Erase, text("he ")]);
        assert_eq!(typing.change("the", now), [Typed::Erase]);
        assert_eq!(typing.change("the", now), []);
    }

    #[test]
    fn letters_beyond_latin_are_whole_characters() {
        let (mut typing, now) = (Typing::default(), Instant::now());
        assert_eq!(typing.change("oʻ", now), [text("oʻ")]);
        assert_eq!(typing.change("oʻq", now), [text("q")]);
        assert_eq!(typing.change("o", now), [Typed::Erase, Typed::Erase]);
        assert_eq!(typing.change("о", now), [Typed::Erase, text("о")], "a Cyrillic o");
    }

    #[test]
    fn a_line_break_is_enter() {
        let (mut typing, now) = (Typing::default(), Instant::now());
        assert_eq!(
            typing.change("a\n\nb", now),
            [text("a"), Typed::Enter, Typed::Enter, text("b")]
        );
    }

    #[test]
    fn once_cleared_the_old_text_is_the_keyboards_from_before_until_it_shows_none() {
        let (mut typing, now) = (Typing::default(), Instant::now());
        assert!(!typing.clear(now), "nothing to clear");
        typing.change("abc", now);
        assert!(typing.clear(now));
        assert_eq!(typing.change("abc", now), [], "not yet cleared");
        assert_eq!(typing.change("", now), []);
        assert_eq!(typing.change("x", now), [text("x")], "typed afresh");
    }

    #[test]
    fn the_same_text_typed_again_later_is_typing() {
        let (mut typing, now) = (Typing::default(), Instant::now());
        typing.change("a", now);
        typing.clear(now);
        assert_eq!(typing.change("a", now + CLEARING * 2), [text("a")]);
    }
}
