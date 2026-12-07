//! A line of text being edited, as the address field edits it: a caret,
//! and a selection running from an anchor to the caret. Places are byte
//! offsets into the text, always on a character's boundary.

use std::ops::Range;

/// Where the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    /// To the start of the word before the caret.
    WordLeft,
    /// To the end of the word after the caret.
    WordRight,
    Home,
    End,
}

/// The text, the caret and the anchor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    text: String,
    caret: usize,
    anchor: usize,
}

impl Field {
    /// The field holding `text`, its caret at the end, nothing selected.
    pub fn set(&mut self, text: &str) {
        self.text = one_line(text);
        self.caret = self.text.len();
        self.anchor = self.caret;
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the caret is.
    #[must_use]
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// What is selected, from its start to its end; empty when nothing is.
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    #[must_use]
    pub fn selected(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
    }

    /// `typed` put in place of the selection (or at the caret), on one
    /// line: what it carries over lines is joined by spaces.
    pub fn insert(&mut self, typed: &str) {
        let typed = one_line(typed);
        let selection = self.selection();
        self.text.replace_range(selection.clone(), &typed);
        self.caret = selection.start + typed.len();
        self.anchor = self.caret;
    }

    /// The selection, else the character before the caret, taken away.
    pub fn backspace(&mut self) {
        if self.selection().is_empty() {
            self.anchor = previous(&self.text, self.caret);
        }
        self.insert("");
    }

    /// The selection, else the character after the caret, taken away.
    pub fn delete(&mut self) {
        if self.selection().is_empty() {
            self.anchor = next(&self.text, self.caret);
        }
        self.insert("");
    }

    /// The caret moved; the selection grown to it when `extend`, else
    /// dropped (a plain Left or Right then lands at its edge).
    pub fn go(&mut self, motion: Motion, extend: bool) {
        let selection = self.selection();
        let to = match motion {
            Motion::Left if !extend && !selection.is_empty() => selection.start,
            Motion::Right if !extend && !selection.is_empty() => selection.end,
            Motion::Left => previous(&self.text, self.caret),
            Motion::Right => next(&self.text, self.caret),
            Motion::WordLeft => word_start(&self.text, self.caret),
            Motion::WordRight => word_end(&self.text, self.caret),
            Motion::Home => 0,
            Motion::End => self.text.len(),
        };
        self.place(to, extend);
    }

    /// The caret put at `at` (a byte offset, brought to a boundary); the
    /// selection grown to it when `extend`.
    pub fn place(&mut self, at: usize, extend: bool) {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        self.caret = at;
        if !extend {
            self.anchor = at;
        }
    }

    /// The word around `at` selected, as a double click selects it.
    pub fn select_word(&mut self, at: usize) {
        self.place(at, false);
        self.anchor = word_start(&self.text, next(&self.text, self.caret));
        self.caret = word_end(&self.text, self.anchor);
    }
}

/// `text` on one line: line breaks become spaces.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

fn previous(text: &str, at: usize) -> usize {
    text[..at].char_indices().next_back().map_or(0, |(place, _)| place)
}

fn next(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |character| at + character.len_utf8())
}

/// A word is letters and digits: an address's dots, slashes and colons
/// part its words, as other browsers part them.
fn is_word(character: char) -> bool {
    character.is_alphanumeric()
}

/// The start of the word before `at`, past what parts words.
fn word_start(text: &str, at: usize) -> usize {
    let before = &text[..at];
    let trimmed = before.trim_end_matches(|character| !is_word(character));
    trimmed.trim_end_matches(is_word).len()
}

/// The end of the word after `at`, past what parts words.
fn word_end(text: &str, at: usize) -> usize {
    let after = &text[at..];
    let skipped = after.len() - after.trim_start_matches(|character| !is_word(character)).len();
    let word = after[skipped..].len() - after[skipped..].trim_start_matches(is_word).len();
    at + skipped + word
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> Field {
        let mut field = Field::default();
        field.set(text);
        field
    }

    #[test]
    fn typing_replaces_the_selection_and_lands_after_it() {
        let mut field = field("https://example.com/");
        field.select_all();
        field.insert("bek");
        assert_eq!((field.text(), field.caret()), ("bek", 3));
        field.insert(".uz\nnext");
        assert_eq!(field.text(), "bek.uz next", "one line");
    }

    #[test]
    fn backspace_and_delete_take_a_whole_character() {
        let mut field = field("oʻzbek");
        field.place(3, false);
        field.backspace();
        assert_eq!(field.text(), "ozbek");
        field.place(0, false);
        field.delete();
        assert_eq!(field.text(), "zbek");
    }

    #[test]
    fn left_and_right_end_a_selection_at_its_edges() {
        let mut field = field("abcdef");
        field.place(2, false);
        field.place(4, true);
        assert_eq!(field.selected(), "cd");
        field.go(Motion::Left, false);
        assert_eq!((field.caret(), field.selected()), (2, ""));
        field.go(Motion::End, true);
        assert_eq!(field.selected(), "cdef");
    }

    #[test]
    fn words_are_parted_by_an_addresses_punctuation() {
        let mut field = field("https://bek.uz/apps");
        field.go(Motion::WordLeft, false);
        assert_eq!(field.caret(), "https://bek.uz/".len());
        field.go(Motion::WordLeft, false);
        assert_eq!(field.caret(), "https://bek.".len());
        field.go(Motion::WordRight, true);
        assert_eq!(field.selected(), "uz");
        field.select_word(10);
        assert_eq!(field.selected(), "bek");
    }

    #[test]
    fn a_place_inside_a_character_comes_back_to_its_start() {
        let mut field = field("ʻa");
        field.place(1, false);
        assert_eq!(field.caret(), 0);
    }
}
