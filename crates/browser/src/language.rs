//! The language the browser's own pages speak: English, as their markup
//! is written, or Uzbek or Russian, by the tables in `ui/words/`. A page's
//! markup is translated before it is built: each text between its tags,
//! and each `placeholder`, `title` and `aria-label`, that a table has.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

const UZBEK: &str = include_str!("../ui/words/uz.tsv");
const RUSSIAN: &str = include_str!("../ui/words/ru.tsv");

/// The attributes whose values are words a person reads.
const ATTRIBUTES: [&str; 3] = ["placeholder", "title", "aria-label"];

static UZBEK_TABLE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| table(UZBEK));
static RUSSIAN_TABLE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| table(RUSSIAN));

/// A language the browser speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Uzbek,
    Russian,
}

impl Language {
    /// The language of `code` (`uz`, `ru-RU`); English for one it does
    /// not speak.
    #[must_use]
    pub fn of(code: &str) -> Self {
        match code.split(['-', '_']).next().unwrap_or_default() {
            "uz" => Language::Uzbek,
            "ru" => Language::Russian,
            _ => Language::English,
        }
    }

    /// Its code, as a page's `lang` and a site's `Accept-Language` name it.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Uzbek => "uz",
            Language::Russian => "ru",
        }
    }

    fn table(self) -> Option<&'static HashMap<&'static str, &'static str>> {
        match self {
            Language::English => None,
            Language::Uzbek => Some(&UZBEK_TABLE),
            Language::Russian => Some(&RUSSIAN_TABLE),
        }
    }

    /// `text`, written in English, in this language: as it is when the
    /// table has no such text.
    #[must_use]
    pub fn text(self, text: &str) -> &str {
        self.table().and_then(|table| table.get(text).copied()).unwrap_or(text)
    }

    /// `markup` with its words in this language.
    #[must_use]
    pub fn markup(self, markup: &str) -> Cow<'_, str> {
        if self == Language::English {
            return Cow::Borrowed(markup);
        }
        let mut out = String::with_capacity(markup.len() * 2);
        for part in parts(markup) {
            match part {
                Part::Tag(tag) => out.push_str(&self.tag(tag)),
                Part::Text(text) => {
                    let words = text.trim();
                    let lead = &text[..text.len() - text.trim_start().len()];
                    let trail = &text[text.trim_end().len()..];
                    out.extend([lead, self.text(words), trail]);
                }
                Part::Kept(text) => out.push_str(text),
            }
        }
        Cow::Owned(out)
    }

    /// A tag with its readable attributes' values in this language.
    fn tag(self, tag: &str) -> Cow<'_, str> {
        let mut out = Cow::Borrowed(tag);
        // From the last value back, so that each one's place stays where
        // it was found.
        for (start, end) in attribute_values(tag).into_iter().rev() {
            let translated = self.text(&tag[start..end]);
            if translated != &tag[start..end] {
                out.to_mut().replace_range(start..end, translated);
            }
        }
        out
    }
}

/// A piece of markup: a tag, a text a person reads, or a text that is not
/// words (a style sheet, an icon's name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part<'a> {
    Tag(&'a str),
    Text(&'a str),
    Kept(&'a str),
}

/// `markup` in its pieces, in order: together they are all of it.
fn parts(markup: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let (mut rest, mut inside) = (markup, "");
    while !rest.is_empty() {
        let end = if rest.starts_with('<') {
            rest.find('>').map_or(rest.len(), |end| end + 1)
        } else {
            rest.find('<').unwrap_or(rest.len())
        };
        let (piece, after) = rest.split_at(end);
        rest = after;
        if piece.starts_with('<') {
            inside = if piece.starts_with("</") { "" } else { tag_name(piece) };
            parts.push(Part::Tag(piece));
        } else if matches!(inside, "x-icon" | "style" | "script") || piece.trim().is_empty() {
            parts.push(Part::Kept(piece));
        } else {
            parts.push(Part::Text(piece));
        }
    }
    parts
}

fn tag_name(tag: &str) -> &str {
    let name = tag.trim_start_matches('<');
    let end = name.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(name.len());
    &name[..end]
}

/// Where the values of a tag's readable attributes are in it.
fn attribute_values(tag: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for name in ATTRIBUTES {
        let opening = format!(" {name}=\"");
        if let Some(at) = tag.find(&opening) {
            let start = at + opening.len();
            if let Some(length) = tag[start..].find('"') {
                found.push((start, start + length));
            }
        }
    }
    found.sort_unstable();
    found
}

fn table(source: &'static str) -> HashMap<&'static str, &'static str> {
    source
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .filter_map(|line| line.split_once('\t'))
        .collect()
}

/// The words a person reads in `markup`, for a test to look up.
#[cfg(test)]
pub(crate) fn words(markup: &str) -> Vec<&str> {
    let mut words = Vec::new();
    for part in parts(markup) {
        match part {
            Part::Text(text) => words.push(text.trim()),
            Part::Tag(tag) => {
                words.extend(attribute_values(tag).into_iter().map(|(a, b)| &tag[a..b]));
            }
            Part::Kept(_) => {}
        }
    }
    words
}

#[cfg(test)]
mod tests;
