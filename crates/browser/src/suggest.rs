//! What the address field could go to, as it is typed in: first what Enter
//! would do with the text (a site, or a search), then the sites kept and
//! the sites visited that it reads as — no site twice.

use std::path::Path;

use crate::address;
use crate::bookmarks::Bookmarks;
use crate::history::{History, bare};

/// How many suggestions there are at most.
const MOST: usize = 6;
/// How many of them may be bookmarks.
const MOST_BOOKMARKS: usize = 2;

/// Where a suggestion comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The words typed, searched for.
    Search,
    /// The text typed, as an address.
    Typed,
    Bookmark,
    History,
}

/// A place the field could go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub source: Source,
    /// What it is called.
    pub title: String,
    /// Where it goes.
    pub uri: String,
}

/// The suggestions for `text`, words searched for at `search`; none for
/// no text.
#[must_use]
pub fn suggestions(
    text: &str,
    (history, bookmarks): (&History, &Bookmarks),
    exists: fn(&Path) -> bool,
    search: &str,
) -> Vec<Suggestion> {
    let Some(uri) = address::resolve_searching(text, exists, search) else {
        return Vec::new();
    };
    let source = if uri.starts_with(search) { Source::Search } else { Source::Typed };
    let mut found = vec![Suggestion { source, title: text.trim().to_owned(), uri }];
    let kept = bookmarks.matching(text, MOST_BOOKMARKS).into_iter();
    let kept = kept.map(|kept| (Source::Bookmark, kept.label(), kept.uri.as_str()));
    let visited = history.matching(text, MOST).into_iter();
    let visited = visited.map(|visit| (Source::History, visit.label(), visit.uri.as_str()));
    for (source, title, uri) in kept.chain(visited) {
        if found.len() == MOST {
            break;
        }
        if !found.iter().any(|shown| same(&shown.uri, uri)) {
            found.push(Suggestion { source, title: title.to_owned(), uri: uri.to_owned() });
        }
    }
    found
}

/// Whether two addresses are one site's page: the same past their schemes,
/// `www.` and a closing `/`.
fn same(one: &str, other: &str) -> bool {
    bare(one).trim_end_matches('/') == bare(other).trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &Path) -> bool {
        false
    }

    #[test]
    fn enter_comes_first_then_what_is_kept_then_what_was_visited_none_twice() {
        let mut history = History::in_memory();
        history.visited("https://bek.uz/", 1);
        history.visited("https://bek.uz/apps", 2);
        let mut bookmarks = Bookmarks::default();
        bookmarks.toggle("https://bek.uz/", "Bek");
        let found = suggestions("bek", (&history, &bookmarks), none, address::SEARCH);
        let sources: Vec<Source> = found.iter().map(|found| found.source).collect();
        assert_eq!(sources, [Source::Search, Source::Bookmark, Source::History]);
        assert_eq!(found[2].uri, "https://bek.uz/apps");
        let typed = suggestions("bek.uz", (&history, &bookmarks), none, address::SEARCH);
        assert_eq!((typed[0].source, typed[0].uri.as_str()), (Source::Typed, "https://bek.uz"));
        assert_eq!(typed.len(), 2, "bek.uz typed is bek.uz/ kept: {typed:?}");
    }
}
