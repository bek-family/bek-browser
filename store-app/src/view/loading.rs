//! The pages before the repository is read: the places of what will be
//! there, brightening and dimming, so that a person sees the store come
//! and not a list of words.

use bek_sdk::i18n::t;
use bek_sdk::ui::Node;

use crate::Msg;

/// How many cards a shelf has room for, and how many rows a list.
const CARDS: usize = 7;
const ROWS: usize = 9;

/// The first page's places; `dim` every other time.
#[must_use]
pub fn home(dim: bool) -> Node<Msg> {
    let cards = (0..CARDS).map(|_| {
        Node::new("div")
            .class("card")
            .child(block("face"))
            .child(block("words"))
            .child(block("few"))
    });
    page(dim)
        .child(block("hero"))
        .child(block("heading-place"))
        .child(Node::new("div").class("shelf").children(cards))
        .child(block("heading-place"))
        .child(rows())
}

/// A list's places.
#[must_use]
pub fn list(dim: bool) -> Node<Msg> {
    page(dim).child(rows())
}

fn page(dim: bool) -> Node<Msg> {
    let page = Node::new("div").class("loading").class_if("dim", dim);
    page.attr("aria-label", t("loading"))
}

fn rows() -> Node<Msg> {
    let rows = (0..ROWS).map(|_| {
        let said = Node::new("div").class("said").child(block("words")).child(block("few"));
        Node::new("div").class("app").child(block("face")).child(said)
    });
    Node::new("div").class("apps").children(rows)
}

/// The place of something of `kind`.
fn block(kind: &str) -> Node<Msg> {
    Node::new("div").class("block").class(kind)
}
