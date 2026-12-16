//! What several pages show of an app: its icon, its row, its card, and
//! the button that gets it, updates it or opens it.

use bek_sdk::bek::phone::store::DeviceKind;
use bek_sdk::i18n::{t, t_with};
use bek_sdk::ui::{Node, Tint, badge, icon};

use crate::shop::{App, State};
use crate::{Msg, StoreApp, pictures, words};

/// The colors an app with no icon has its letter on, by its name.
const TINTS: [Tint; 6] =
    [Tint::Blue, Tint::Green, Tint::Purple, Tint::Orange, Tint::Teal, Tint::Pink];

/// An icon that is a button, named as a screen reader says it.
#[must_use]
pub fn key(name: &str, word: &str, message: Msg) -> Node<Msg> {
    icon(name).class("key").attr("aria-label", t(word)).on_tap(message)
}

/// `app`'s icon, `width` pixels wide: its own, or its letter.
#[must_use]
pub fn face(app: &App, width: u32) -> Node<Msg> {
    let listing = &app.listing;
    let own = app.page.as_ref().and_then(|page| page.icon.as_ref());
    let face = own.map_or_else(|| letter(app), |own| pictures::shown(own, width, &listing.title));
    face.class("face")
}

/// `app`'s letter on its color.
fn letter(app: &App) -> Node<Msg> {
    let sum: usize = app.listing.name.bytes().map(usize::from).sum();
    let letter = app.listing.title.chars().take(1).flat_map(char::to_uppercase);
    Node::new("div")
        .class("letter")
        .var("--tint", TINTS[sum % TINTS.len()].token())
        .text(letter.collect::<String>())
}

/// `app` in a list: its icon, its name, what it is about, its button. A
/// tap opens its page.
#[must_use]
pub fn row(app: &App, device: DeviceKind) -> Node<Msg> {
    let about = match &app.state {
        State::Failed(_) => t("failed"),
        _ if app.is_elsewhere(device) => t("phone-only"),
        _ => app.listing.about.clone(),
    };
    let said = Node::new("div")
        .class("said")
        .child(Node::new("b").text(app.listing.title.clone()))
        .child(Node::new("small").text(about));
    Node::new("div")
        .class("app")
        .child(face(app, 56))
        .child(said)
        .child(button(app))
        .on_tap(Msg::Open(app.listing.name.clone()))
        .key(app.listing.name.clone())
}

/// `apps`' rows, in as many columns as the window has room for.
#[must_use]
pub fn rows(apps: &[&App], device: DeviceKind) -> Node<Msg> {
    Node::new("div").class("apps").children(apps.iter().map(|app| row(app, device)))
}

/// `app` on a shelf: its icon over its name and its kind.
#[must_use]
pub fn card(app: &App) -> Node<Msg> {
    Node::new("div")
        .class("card")
        .child(face(app, 88))
        .child(Node::new("b").text(app.listing.title.clone()))
        .child(Node::new("small").text(words::kind(app)))
        .on_tap(Msg::Open(app.listing.name.clone()))
        .key(app.listing.name.clone())
}

/// What a person would do with `app` next: get it, update it, open it; or
/// how far that is.
#[must_use]
pub fn button(app: &App) -> Node<Msg> {
    let name = app.listing.name.clone();
    let (words, kind, message) = match &app.state {
        State::Absent => (t("get"), "get", Some(Msg::Install(name))),
        State::Old => (t("update"), "get", Some(Msg::Install(name))),
        State::Failed(_) => (t("retry"), "get", Some(Msg::Install(name))),
        State::Ready => (t("open"), "open", Some(Msg::Launch(name))),
        State::Fetching(percent) => {
            (t_with("percent", &[("percent", u32::from(*percent).into())]), "busy", None)
        }
        State::Installing => (t("installing"), "busy", None),
    };
    let button = Node::new("button").class("do").class(kind).text(words);
    match message {
        Some(message) => button.on_tap(message),
        // Taps on it are its own, and do nothing.
        None => button.attr("disabled", ""),
    }
}

/// A list's title, and a way to more of it at its end.
#[must_use]
pub fn heading(words: String, end: Option<Node<Msg>>) -> Node<Msg> {
    Node::new("div").class("heading").child(Node::new("h2").text(words)).child_if(end)
}

/// How many apps wait for an update, when some do.
#[must_use]
pub fn waiting(store: &StoreApp) -> Option<Node<Msg>> {
    let old = store.shop.old().len();
    (old > 0).then(|| badge(old.to_string()))
}

/// What a page says in place of what it has not.
#[must_use]
pub fn nothing(icon_name: &str, title: &str, text: &str) -> Node<Msg> {
    bek_sdk::ui::empty(icon_name, t(title), t(text))
}
