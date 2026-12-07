//! A tab's page: a WebKit view in the window's stack, which tells the
//! core what it says about itself — its title, its address, whether it is
//! loading, and whether it can go back or forward.

use std::rc::{Rc, Weak};

use browser::tabs::TabId;
use browser::{Event, News};
use gtk::prelude::*;
use webkit::prelude::*;

use crate::shell::Shell;

/// A page made for `tab`, put in the stack, and sent to `uri`.
pub fn open(shell: &Rc<Shell>, tab: TabId, uri: &str) {
    let page = webkit::WebView::new();
    page.set_hexpand(true);
    page.set_vexpand(true);
    report(&Rc::downgrade(shell), tab, &page);
    shell.stack.add_child(&page);
    shell.pages.borrow_mut().insert(tab, page.clone());
    if let Some(shot) = &shell.shot {
        shot.watch(&page);
    }
    page.load_uri(uri);
}

/// What `page` says about itself, told to the core as `tab`'s news.
fn report(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let told = shell.clone();
    page.connect_title_notify(move |page| {
        let title = page.title().map(String::from).unwrap_or_default();
        tell(&told, tab, News::Title(title));
    });
    let told = shell.clone();
    page.connect_uri_notify(move |page| {
        tell(&told, tab, News::Address(page.uri().map(String::from).unwrap_or_default()));
    });
    let told = shell.clone();
    page.connect_is_loading_notify(move |page| tell(&told, tab, News::Loading(page.is_loading())));
    let told = shell.clone();
    page.connect_load_changed(move |page, _| {
        let news = News::History { back: page.can_go_back(), forward: page.can_go_forward() };
        tell(&told, tab, news);
    });
}

fn tell(shell: &Weak<Shell>, tab: TabId, news: News) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::Page { tab, news });
    }
}
