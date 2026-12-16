//! The repository's pictures, as the pages show them: each asked of the
//! device at the width it is shown at, a place held for it until it comes.

use std::cell::RefCell;
use std::collections::BTreeSet;

use bek_sdk::bek::phone::store::{self, Picture};
use bek_sdk::ui::Node;

thread_local! {
    /// The pictures asked for that have not come.
    static WAITED: RefCell<BTreeSet<(String, u32)>> = const { RefCell::new(BTreeSet::new()) };
}

/// `picture`, `width` of the page's pixels wide; its place until it comes.
#[must_use]
pub fn shown<M>(picture: &Picture, width: u32, words: &str) -> Node<M> {
    let handle = store::show(&picture.file, width);
    WAITED.with_borrow_mut(|waited| {
        let asked = (picture.file.clone(), width);
        if handle.is_some() { waited.remove(&asked) } else { waited.insert(asked) }
    });
    match handle {
        Some(handle) => Node::new("img").attr("src", handle.to_string()).attr("alt", words),
        None => Node::new("div").class("waited"),
    }
}

/// `picture` asked for before it is shown, for it to be there then.
pub fn ahead(picture: &Picture, width: u32) {
    store::show(&picture.file, width);
}

/// Whether one waited for has come, for the page to be made again.
#[must_use]
pub fn came() -> bool {
    WAITED.with_borrow(|waited| {
        waited.iter().any(|(file, width)| store::show(file, *width).is_some())
    })
}
