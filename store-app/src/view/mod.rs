//! The store's pages: the way between them — down the side of a wide
//! window, along the foot of a narrow one — the search over them, and the
//! page open: a tab's, what a search found, or an app's, over them.

mod app;
mod home;
mod library;
mod lists;
mod loading;
mod parts;
mod shots;

use bek_sdk::i18n::t;
use bek_sdk::ui::{Node, icon, nav_bar, nav_item, search};

use crate::shop::Category;
use crate::{Msg, StoreApp, Tab, words};

/// The page as `store` is now.
#[must_use]
pub fn page(store: &StoreApp) -> Node<Msg> {
    let open = store.open();
    let searching = !store.typed.trim().is_empty();
    let under = open.is_some() || searching;
    let main = Node::new("div")
        .class("main")
        .child(top(store, open.is_some()))
        .child(scrolled(tab(store), &format!("{:?}", store.tab)).class_if("under", under))
        .child_if(searching.then(|| {
            let found = lists::found(&store.shop, store.typed.trim());
            scrolled(found, "found").class_if("under", open.is_some())
        }))
        .child_if(open.map(|shown| scrolled(app::page(store, shown), &shown.listing.name)));
    Node::new("div")
        .class("store")
        .child(side(store))
        .child(main)
        .child(foot(store))
        .child_if(open.and_then(|shown| shots::whole(store, shown)))
        .child_if(open.filter(|_| store.asking).map(app::question))
}

fn tab(store: &StoreApp) -> Node<Msg> {
    if store.is_loading() {
        return match store.tab {
            Tab::Home => loading::home(store.is_dim()),
            Tab::Apps(_) | Tab::Library => loading::list(store.is_dim()),
        };
    }
    match store.tab {
        Tab::Home => home::page(store),
        Tab::Apps(category) => lists::of_kind(&store.shop, category),
        Tab::Library => library::page(&store.shop),
    }
}

/// `content` scrolled on its own, in the middle of a wide window: what it
/// is, `key`, keeps how far.
fn scrolled(content: Node<Msg>, key: &str) -> Node<Msg> {
    Node::new("div").class("scrolled").child(content.class("content")).key(key)
}

/// What is over the pages: the way back from an app's, and the search.
fn top(store: &StoreApp, inside: bool) -> Node<Msg> {
    let back = inside.then(|| parts::key("arrow_back", "back", Msg::Back));
    let brand = Node::new("div").class("brand").child(mark()).child(name());
    let field = search((&store.typed, &t("search-hint")), Msg::Typed);
    let clear = parts::key("close", "search-clear", Msg::Typed(String::new())).class("clear");
    let field = field.child_if((!store.typed.is_empty()).then_some(clear));
    Node::new("div")
        .class("top")
        .class_if("inside", inside)
        .child_if(back)
        .child(brand)
        .child(field)
}

/// The store's mark, a bag on its color, and its name.
fn mark() -> Node<Msg> {
    Node::new("div").class("mark").child(icon("shopping_bag"))
}

fn name() -> Node<Msg> {
    Node::new("b").class("name").text(t("store-name"))
}

/// The way between the pages, down a wide window's side.
fn side(store: &StoreApp) -> Node<Msg> {
    let item = |tab: Tab, icon_name: &str, words: String| {
        let chosen = store.tab == tab && store.typed.is_empty();
        Node::new("div")
            .class("way")
            .class_if("chosen", chosen)
            .child(icon(icon_name))
            .child(Node::new("span").text(words))
            .on_tap(Msg::Tab(tab))
    };
    let kinds = Category::ALL.map(|category| {
        item(Tab::Apps(Some(category)), category.icon(), words::category(category))
    });
    Node::new("div")
        .class("side")
        .child(Node::new("div").class("brand").child(mark()).child(name()))
        .child(item(Tab::Home, "home", t("tab-home")))
        .child(item(Tab::Apps(None), "grid_view", t("tab-apps")))
        .child(Node::new("small").text(t("categories")))
        .children(kinds)
        .child(Node::new("div").class("rest"))
        .child(
            item(Tab::Library, "download_done", t("tab-library")).child_if(parts::waiting(store)),
        )
}

/// The way between the pages, along a narrow window's foot.
fn foot(store: &StoreApp) -> Node<Msg> {
    let apps = matches!(store.tab, Tab::Apps(_));
    let library = store.tab == Tab::Library;
    nav_bar([
        nav_item("home", t("tab-home"), store.tab == Tab::Home, Msg::Tab(Tab::Home)),
        nav_item("grid_view", t("tab-apps"), apps, Msg::Tab(Tab::Apps(None))),
        nav_item("download_done", t("tab-library"), library, Msg::Tab(Tab::Library))
            .child_if(parts::waiting(store)),
    ])
}
