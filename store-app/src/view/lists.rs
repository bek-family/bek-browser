//! The apps of a kind, or all of them, the kinds to choose from over
//! them; and what a search found.

use bek_sdk::i18n::{t, t_with};
use bek_sdk::ui::{Node, chip, chips, title};

use super::home;
use super::parts::{self, heading, nothing};
use crate::shop::{Category, Shop};
use crate::{Msg, Tab, words};

/// The apps of `category`, or all.
#[must_use]
pub fn of_kind(shop: &Shop, category: Option<Category>) -> Node<Msg> {
    let name = category.map_or_else(|| t("tab-apps"), words::category);
    let page = Node::new("div").child(title(name)).child_if(home::unreached(shop));
    if !shop.is_known() {
        return page.child(home::empty(shop));
    }
    let kinds = [None].into_iter().chain(Category::ALL.map(Some)).map(|kind| {
        let words = kind.map_or_else(|| t("category-all"), words::category);
        chip(words, kind == category, Msg::Tab(Tab::Apps(kind)))
    });
    page.child(chips(kinds).class("kinds")).child(parts::rows(&shop.of(category), shop.device))
}

/// What `typed` finds.
#[must_use]
pub fn found(shop: &Shop, typed: &str) -> Node<Msg> {
    let apps = shop.search(typed);
    if apps.is_empty() {
        return Node::new("div").child(nothing("search", "found-nothing", "found-nothing-hint"));
    }
    let words = t_with("found", &[("count", apps.len().into())]);
    Node::new("div").child(heading(words, None)).child(parts::rows(&apps, shop.device))
}
