//! An app's page: what it is and the button that gets it, its
//! screenshots, what it says of itself, what is new, what it may do, and
//! others of its kind.

use bek_sdk::bek::phone::store::{DeviceKind, Page};
use bek_sdk::i18n::{t, t_with};
use bek_sdk::ui::{ListTile, Node, Weight, button, dialog, icon, section, switch};

use super::parts::{self, heading};
use super::shots;
use crate::shop::{App, Shop, State};
use crate::{Msg, StoreApp, words};

/// How many letters of what an app says of itself are shown before "More".
const BEGINNING: usize = 320;
/// How many others of its kind are shown.
const OTHERS: usize = 6;

/// The page of `app`.
#[must_use]
pub fn page(store: &StoreApp, app: &App) -> Node<Msg> {
    let shop = &store.shop;
    let news = app.page.as_ref().map(|page| page.news.as_str()).filter(|news| !news.is_empty());
    Node::new("div")
        .class("about")
        .child(head(app, shop))
        .child_if(trouble(app))
        .child_if(elsewhere(app, shop))
        .child(facts(app))
        .child_if(shots::strip(app))
        .child(heading(t("about"), None))
        .child(description(store, app))
        .child_if(news.map(|_| heading(t("news"), None)))
        .child_if(news.map(|news| Node::new("div").class("prose").child(paragraph(news))))
        .child(heading(t("needs"), None))
        .child(needs(app))
        .child_if(app.page.as_ref().and_then(site))
        .child_if(others(app, shop))
}

/// Its icon, its name, who made it, and the button.
fn head(app: &App, shop: &Shop) -> Node<Msg> {
    let publisher = app.page.as_ref().map(|page| page.publisher.clone());
    let publisher = publisher.filter(|publisher| !publisher.is_empty());
    let said = Node::new("div")
        .class("said")
        .child(Node::new("h1").text(app.listing.title.clone()))
        .child_if(publisher.map(|name| Node::new("div").class("by").text(name)))
        .child(Node::new("small").text(app.listing.about.clone()));
    Node::new("div").class("title").child(parts::face(app, 112)).child(said).child(acts(app, shop))
}

/// All a person does with the app, in one place: the button that gets it
/// or opens it, and, once it is installed, the rest beside it.
fn acts(app: &App, shop: &Shop) -> Node<Msg> {
    let name = app.listing.name.clone();
    let open = app.state == State::Old;
    let home = app.is_installed() && shop.device == DeviceKind::Phone;
    let more = Node::new("div")
        .class("more")
        .child_if(open.then(|| side_act("play_arrow", "open", Msg::Launch(name.clone()))))
        .child_if(home.then(|| side_act("add", "add-to-home", Msg::AddToHome(name.clone()))))
        .child(side_act("delete", "remove", Msg::Ask(true)).class("remove"));
    let more = app.is_installed().then_some(more);
    Node::new("div").class("acts").child(act(app)).child_if(more)
}

/// An act beside the main one: its icon and its word.
fn side_act(icon_name: &str, word: &str, message: Msg) -> Node<Msg> {
    Node::new("div")
        .class("act")
        .child(icon(icon_name))
        .child(Node::new("span").text(t(word)))
        .on_tap(message)
}

/// The app's button; while it comes, how far it is.
fn act(app: &App) -> Node<Msg> {
    let (done, words) = match &app.state {
        State::Fetching(percent) => {
            let percent = u32::from(*percent);
            (percent, t_with("fetching", &[("percent", percent.into())]))
        }
        State::Installing => (100, t("installing-now")),
        _ => return parts::button(app).class("large"),
    };
    Node::new("div")
        .class("coming")
        .child(Node::new("progress").attr("value", done.to_string()).attr("max", "100"))
        .child(Node::new("small").text(words))
}

/// Why it was not installed, when it was not.
fn trouble(app: &App) -> Option<Node<Msg>> {
    let State::Failed(why) = &app.state else {
        return None;
    };
    Some(note("error", t_with("failed-why", &[("why", why.as_str().into())])).class("trouble"))
}

/// That what it does, only a Bek phone can, when this is none.
fn elsewhere(app: &App, shop: &Shop) -> Option<Node<Msg>> {
    app.is_elsewhere(shop.device).then(|| note("smartphone", t("phone-only-why")))
}

fn note(icon_name: &str, words: String) -> Node<Msg> {
    Node::new("div").class("note").child(icon(icon_name)).child(Node::new("span").text(words))
}

/// Its size, its version, when that came out, and its kind.
fn facts(app: &App) -> Node<Msg> {
    let fact = |word: &str, value: String| {
        Node::new("div")
            .class("fact")
            .child(Node::new("small").text(t(word)))
            .child(Node::new("b").text(value))
    };
    let updated = app.page.as_ref().map(|page| words::day(&page.updated));
    let size = (app.listing.size > 0).then(|| fact("size", words::size(app.listing.size)));
    Node::new("div")
        .class("facts")
        .child_if(size)
        .child(fact("version", app.listing.version.clone()))
        .child_if(updated.map(|day| fact("updated", day)))
        .child_if(app.category().map(|category| fact("category", words::category(category))))
}

/// What it says of itself: its beginning, until a person asks for more.
fn description(store: &StoreApp, app: &App) -> Node<Msg> {
    let whole = app.page.as_ref().map(|page| page.description.as_str());
    let whole = whole.filter(|text| !text.is_empty()).unwrap_or(&app.listing.about);
    let long = whole.chars().count() > BEGINNING;
    let text = Node::new("div").class("prose");
    if !long {
        return text.children(whole.split("\n\n").map(paragraph));
    }
    let (word, next) = if store.whole { ("less", false) } else { ("more", true) };
    let text = if store.whole {
        text.children(whole.split("\n\n").map(paragraph))
    } else {
        text.children(beginning(whole).split("\n\n").map(paragraph))
    };
    text.child(button(t(word), Weight::Text, Msg::Whole(next)).class("more"))
}

/// The beginning of `text`, up to a word's end, and "…".
fn beginning(text: &str) -> String {
    let cut: String = text.chars().take(BEGINNING).collect();
    let end = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    [cut[..end].trim_end_matches([',', '.', ' ', '\n']), "…"].concat()
}

/// A paragraph, its lines one.
fn paragraph(text: &str) -> Node<Msg> {
    Node::new("p").text(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What it may do: a switch each, when it is installed, to take it back.
fn needs(app: &App) -> Node<Msg> {
    let needs = app.needs();
    if needs.is_empty() {
        return note("verified_user", t("needs-nothing")).class("plain");
    }
    let rows = needs.into_iter().map(|need| {
        let (words, where_to) = words::need(app, &need);
        let mark = Node::new("div").class("need").child(icon(words::need_icon(&need)));
        let tile = ListTile::new(words).leading(mark);
        let tile = match where_to {
            Some(where_to) => tile.subtitle(where_to),
            None => tile,
        };
        if !app.is_installed() {
            return Node::from(tile).key(need);
        }
        let (name, asked) = (app.listing.name.clone(), need.clone());
        let on = app.allowed.contains(&need);
        let turn = switch(on, move |on| Msg::Allow(name.clone(), asked.clone(), on));
        Node::from(tile.trailing(turn)).key(need)
    });
    section(rows)
}

/// Its site, opened in the device's browser.
fn site(page: &Page) -> Option<Node<Msg>> {
    let address = Some(page.website.clone()).filter(|address| !address.is_empty())?;
    let shown = address.trim_start_matches("https://").trim_end_matches('/').to_owned();
    let mark = Node::new("div").class("need").child(icon("code"));
    let tile = ListTile::new(t("site")).subtitle(shown).leading(mark);
    Some(section([tile.trailing(icon("open_in_new")).on_tap(Msg::Browse(address)).into()]))
}

/// Others of its kind.
fn others(app: &App, shop: &Shop) -> Option<Node<Msg>> {
    let kind = app.category()?;
    let others =
        shop.of(Some(kind)).into_iter().filter(|other| other.listing.name != app.listing.name);
    let cards: Vec<Node<Msg>> = others.take(OTHERS).map(parts::card).collect();
    (!cards.is_empty()).then(|| {
        Node::new("div")
            .child(heading(t("others"), None))
            .child(Node::new("div").class("shelf").children(cards))
    })
}

/// Whether to remove `app`, asked: what it keeps goes with it.
#[must_use]
pub fn question(app: &App) -> Node<Msg> {
    let title = t_with("remove-title", &[("app", app.listing.title.as_str().into())]);
    let remove = Msg::Remove(app.listing.name.clone());
    dialog(
        title,
        t("remove-text"),
        [
            button(t("cancel"), Weight::Text, Msg::Ask(false)),
            button(t("remove"), Weight::Filled, remove).class("danger"),
        ],
    )
}
