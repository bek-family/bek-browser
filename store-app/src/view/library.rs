//! The apps on this device: those the repository has newer, to update
//! one by one or at once, and all that are installed.

use bek_sdk::i18n::t;
use bek_sdk::ui::{Node, Weight, button, title};

use super::home;
use super::parts::{self, heading, nothing};
use crate::shop::Shop;
use crate::{Msg, Tab};

/// The library of `shop`.
#[must_use]
pub fn page(shop: &Shop) -> Node<Msg> {
    let check = if shop.reading {
        Node::new("small").text(t("checking"))
    } else {
        button(t("check"), Weight::Tonal, Msg::Refresh)
    };
    let head = Node::new("div").class("head").child(title(t("tab-library"))).child(check);
    let page = Node::new("div").child(head).child_if(home::unreached(shop));
    let (old, installed) = (shop.old(), shop.installed());
    if installed.is_empty() {
        let look = button(t("look"), Weight::Filled, Msg::Tab(Tab::Home));
        return page
            .child(nothing("download_done", "none-installed", "none-installed-hint").child(look));
    }
    let updates = (!old.is_empty()).then(|| {
        let all = button(t("update-all"), Weight::Filled, Msg::UpdateAll);
        Node::new("div")
            .child(heading(t("updates"), Some(all)))
            .child(parts::rows(&old, shop.device))
            .key("updates")
    });
    let fresh = old.is_empty().then(|| {
        Node::new("div")
            .class("fresh")
            .child(bek_sdk::ui::icon("check_circle"))
            .child(Node::new("span").text(t("all-fresh")))
            .key("fresh")
    });
    page.child_if(updates).child_if(fresh).child(
        Node::new("div")
            .child(heading(t("installed"), None))
            .child(parts::rows(&installed, shop.device))
            .key("installed"),
    )
}
