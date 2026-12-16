//! The first page: a banner, turned every few seconds; the repository's
//! shelves; and all the apps.

use bek_sdk::bek::phone::store::Banner;
use bek_sdk::i18n::t;
use bek_sdk::ui::{Node, Weight, button};

use super::parts::{self, heading, nothing};
use crate::shop::Shop;
use crate::{Msg, StoreApp, pictures, turned};

/// How wide a banner's pictures are asked for: as wide as the page's
/// content is at most, and the room at its end.
const GROUND: u32 = 1120;
const ART: u32 = 360;

/// The first page of `store`.
#[must_use]
pub fn page(store: &StoreApp) -> Node<Msg> {
    let shop = &store.shop;
    if !shop.is_known() {
        return Node::new("div").child(empty(shop));
    }
    let banner = shop.banners.get(store.banner).or(shop.banners.first());
    let shelves = shop.shelves.iter().map(|shelf| {
        let apps = shelf.apps.iter().filter_map(|name| shop.find(name));
        Node::new("div")
            .child(heading(shelf.title.clone(), None))
            .child(Node::new("div").class("shelf").children(apps.map(parts::card)))
            .key(shelf.title.clone())
    });
    Node::new("div")
        .child_if(unreached(shop))
        .child_if(banner.map(|shown| hero(store, shown)))
        .children(shelves)
        .child(heading(t("all-apps"), None))
        .child(parts::rows(&shop.of(None), shop.device))
}

/// The banner `shown`: its app's, its words over its picture; swiped, or
/// its arrows pressed, the next one.
fn hero(store: &StoreApp, shown: &Banner) -> Node<Msg> {
    for banner in &store.shop.banners {
        pictures::ahead(&banner.ground, GROUND);
        banner.art.iter().for_each(|art| pictures::ahead(art, ART));
    }
    let words = Node::new("div")
        .class("pitch")
        .child(Node::new("b").text(shown.title.clone()))
        .child(Node::new("span").text(shown.text.clone()))
        .child(Node::new("div").class("see").text(t("see")));
    let art = shown.art.as_ref().map(|art| pictures::shown(art, ART, "").class("art"));
    let card = Node::new("div")
        .class("hero")
        .child(pictures::shown(&shown.ground, GROUND, "").class("ground"))
        .child(words)
        .child_if(art)
        .on_tap(Msg::Open(shown.app.clone()))
        .on_swipe(|way| Msg::Turn(turned(way)))
        .key(shown.app.clone());
    let many = store.shop.banners.len() > 1;
    let arrow = |name, word, by| parts::key(name, word, Msg::Turn(by)).class("arrow").class(name);
    Node::new("div")
        .class("banners")
        .child(card)
        .child_if(many.then(|| arrow("chevron_left", "before", -1)))
        .child_if(many.then(|| arrow("chevron_right", "after", 1)))
        .child_if(many.then(|| dots(store)))
}

/// A dot a banner, the one shown longer.
fn dots(store: &StoreApp) -> Node<Msg> {
    let dots = (0..store.shop.banners.len())
        .map(|at| Node::new("i").class_if("chosen", at == store.banner));
    Node::new("div").class("dots").children(dots)
}

/// That the repository could not be reached, over what is kept of it.
pub(super) fn unreached(shop: &Shop) -> Option<Node<Msg>> {
    shop.failure.as_ref().filter(|_| !shop.reading).map(|_| {
        Node::new("div")
            .class("unreached")
            .child(bek_sdk::ui::icon("wifi_off"))
            .child(Node::new("span").text(t("unreached")))
            .child(button(t("retry"), Weight::Text, Msg::Refresh))
    })
}

/// What the page says when the repository could not be read and never was,
/// or lists nothing.
pub(super) fn empty(shop: &Shop) -> Node<Msg> {
    if shop.failure.is_none() {
        return nothing("storefront", "no-apps", "no-apps-hint");
    }
    let retry = button(t("retry"), Weight::Filled, Msg::Refresh);
    nothing("wifi_off", "no-network", "no-network-hint").child(retry)
}
