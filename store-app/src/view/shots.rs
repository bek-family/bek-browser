//! An app's screenshots: side by side on its page, and one whole over the
//! page, swiped to the next.

use bek_sdk::bek::phone::store::Picture;
use bek_sdk::ui::Node;

use super::parts;
use crate::shop::App;
use crate::{Msg, StoreApp, pictures, turned};

/// How wide a screenshot is on the page, and whole.
const SMALL: u32 = 236;
const WHOLE: u32 = 536;

/// `app`'s screenshots, side by side.
#[must_use]
pub fn strip(app: &App) -> Option<Node<Msg>> {
    let shots = &app.page.as_ref().filter(|page| !page.shots.is_empty())?.shots;
    let shown = shots.iter().enumerate().map(|(at, shot)| {
        pictures::shown(shot, SMALL, &app.listing.title)
            .class("shot")
            .on_tap(Msg::Shot(Some(at)))
            .key(shot.file.clone())
    });
    Some(Node::new("div").class("shots").children(shown))
}

/// The screenshot a person opened, whole, over the page.
#[must_use]
pub fn whole(store: &StoreApp, app: &App) -> Option<Node<Msg>> {
    let shots = &app.page.as_ref()?.shots;
    let at = store.shot?;
    let shot: &Picture = shots.get(at)?;
    let to = move |by: i8| {
        let next = at.saturating_add_signed(by.into());
        Msg::Shot(Some(next))
    };
    let last = at + 1 == shots.len();
    let picture = pictures::shown(shot, WHOLE, &app.listing.title)
        .class("picture")
        .on_tap(Msg::Shot(None))
        .key(shot.file.clone());
    let frame = Node::new("div").class("frame").child(picture).on_swipe(move |way| {
        if last && turned(way) > 0 { Msg::Shot(Some(at)) } else { to(turned(way)) }
    });
    let arrow = |name, word, by| parts::key(name, word, to(by)).class("arrow").class(name);
    Some(
        Node::new("x-dialog")
            .class("viewer")
            .child(frame)
            .child_if((at > 0).then(|| arrow("chevron_left", "before", -1)))
            .child_if((!last).then(|| arrow("chevron_right", "after", 1)))
            .child(parts::key("close", "close", Msg::Shot(None)).class("shut")),
    )
}
