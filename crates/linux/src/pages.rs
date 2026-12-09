//! A tab's page: a WebKit view in the window's stack. It tells the core
//! what it says about itself — its title, address, icon, how far it has
//! loaded, what finding in it found — and what it asks: a new window, a
//! link in a tab behind it, a permission, to be trusted, to be closed. A
//! page that fails shows the browser's own page saying why.

use std::rc::{Rc, Weak};

use browser::News;
use browser::language::Language;
use browser::tabs::{Picture, TabId};
use browser::{Effect, Event, error_page};
use gtk::gdk;
use webkit::prelude::*;

use crate::shell::Shell;
use crate::{questions, settings};

/// The type a server says a WebAssembly file is by.
const WASM: &str = "application/wasm";
/// How many matches finding counts at most.
const MOST_MATCHES: u32 = 1000;
/// What finds the Bek app a page says is its own, once it has loaded, and
/// tells the browser: its address, or nothing.
const FIND_APP_LINK: &str = "(() => { \
    const link = document.querySelector('link[rel~=\"bek-app\"][href]'); \
    window.webkit.messageHandlers.bekApp.postMessage(link ? link.href : ''); })();";

/// The language the window's pages of its own speak.
pub fn language(shell: &Weak<Shell>) -> Language {
    let shell = shell.upgrade();
    let core = shell.as_ref().and_then(|shell| shell.core.try_borrow().ok());
    core.map(|core| core.language()).unwrap_or_default()
}

/// A page made for `tab` — of the window's own session, a private
/// window's — put in the stack, and sent to `uri`.
pub fn open(shell: &Rc<Shell>, tab: TabId, uri: &str) {
    let page = match &shell.session {
        Some(session) => webkit::WebView::builder().network_session(session).build(),
        None => webkit::WebView::new(),
    };
    show(shell, tab, &page);
    page.load_uri(uri);
}

/// The page WebKit made for a page's new window, now `tab`'s.
pub fn adopt(shell: &Rc<Shell>, tab: TabId) {
    let page = shell.adopting.borrow_mut().take();
    if let Some(page) = page {
        show(shell, tab, &page);
    }
}

/// `page` made `tab`'s: in the stack, listened to.
fn show(shell: &Rc<Shell>, tab: TabId, page: &webkit::WebView) {
    page.set_hexpand(true);
    page.set_vexpand(true);
    let told = Rc::downgrade(shell);
    report(&told, tab, page);
    behave(&told, tab, page);
    app_link(&told, tab, page);
    questions::listen(&told, tab, page);
    settings::protect(page);
    shell.stack.add_child(page);
    shell.pages.borrow_mut().insert(tab, page.clone());
    if let Some(shot) = &shell.shot {
        shot.watch(page);
    }
}

/// What `page` says about itself, told to the core as `tab`'s news.
fn report(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let told = shell.clone();
    page.connect_title_notify(move |page| {
        tell(&told, tab, News::Title(page.title().map(String::from).unwrap_or_default()));
    });
    let told = shell.clone();
    page.connect_uri_notify(move |page| {
        tell(&told, tab, News::Address(page.uri().map(String::from).unwrap_or_default()));
    });
    let told = shell.clone();
    page.connect_is_loading_notify(move |page| tell(&told, tab, News::Loading(page.is_loading())));
    let told = shell.clone();
    page.connect_estimated_load_progress_notify(move |page| {
        let percent = (page.estimated_load_progress() * 100.0).round().clamp(0.0, 100.0) as u8;
        tell(&told, tab, News::Progress(percent));
    });
    let told = shell.clone();
    page.connect_load_changed(move |page, event| {
        let news = News::History { back: page.can_go_back(), forward: page.can_go_forward() };
        tell(&told, tab, news);
        if event == webkit::LoadEvent::Committed {
            let trusted = page.tls_info().is_none_or(|(_, errors)| errors.is_empty());
            tell(&told, tab, News::Trusted(trusted));
        }
    });
    let told = shell.clone();
    page.connect_favicon_notify(move |page| {
        tell(&told, tab, News::Icon(page.favicon().and_then(|icon| picture(&icon))));
    });
    let told = shell.clone();
    page.connect_zoom_level_notify(move |page| {
        tell(&told, tab, News::Zoom((page.zoom_level() * 100.0).round() as u16));
    });
    report_finding(shell, tab, page);
}

/// How many matches finding in `page` found.
fn report_finding(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let Some(finder) = page.find_controller() else {
        return;
    };
    let told = shell.clone();
    finder.connect_found_text(move |_, count| tell(&told, tab, News::Found(count)));
    let told = shell.clone();
    finder.connect_failed_to_find_text(move |_| tell(&told, tab, News::Found(0)));
}

/// What `page` asks of the browser: new windows, links in tabs behind it,
/// to be closed; and what it shows when it fails.
fn behave(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let told = shell.clone();
    page.connect_create(move |page, _| {
        let shell = told.upgrade()?;
        // Its scripts of its own, so that what it tells is its own tab's.
        let scripts = webkit::UserContentManager::new();
        let made =
            webkit::WebView::builder().related_view(page).user_content_manager(&scripts).build();
        shell.adopting.replace(Some(made.clone()));
        shell.send(Event::Page { tab, news: News::Created });
        Some(made.upcast())
    });
    decide(shell, tab, page);
    let told = shell.clone();
    page.connect_close(move |_| tell(&told, tab, News::CloseRequested));
    let told = shell.clone();
    page.connect_load_failed(move |page, _, uri, error| {
        let interrupted = error.matches(webkit::NetworkError::Cancelled)
            || error.matches(webkit::PolicyError::FrameLoadInterruptedByPolicyChange);
        if interrupted {
            return false;
        }
        tell(&told, tab, News::Failed);
        let failed = error_page::failed(uri, error.message(), language(&told));
        page.load_alternate_html(&failed, uri, None);
        true
    });
}

/// What `page` is not let load itself: a link to open in a tab behind
/// it, and a Bek app it leads to, are the core's to open.
fn decide(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let told = shell.clone();
    page.connect_decide_policy(move |page, decision, kind| {
        let behind = (kind == webkit::PolicyDecisionType::NavigationAction)
            .then(|| link_behind(decision))
            .flatten();
        let news = match (behind, app_led_to(decision, kind)) {
            (Some(uri), _) => News::OpenBehind(uri),
            (None, Some(uri)) => {
                // A page that has shown nothing yet gives its tab to the app.
                let list = page.back_forward_list();
                let here = list.and_then(|list| list.current_item()).is_none();
                News::App { uri, here }
            }
            (None, None) => return false,
        };
        decision.ignore();
        tell(&told, tab, news);
        true
    });
}

/// The Bek app `page` says is its own, told to the core each time a page
/// of it loads.
fn app_link(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let Some(scripts) = page.user_content_manager() else {
        return;
    };
    scripts.register_script_message_handler("bekApp", None);
    scripts.add_script(&webkit::UserScript::new(
        FIND_APP_LINK,
        webkit::UserContentInjectedFrames::TopFrame,
        webkit::UserScriptInjectionTime::End,
        &[],
        &[],
    ));
    let told = shell.clone();
    scripts.connect_script_message_received(Some("bekApp"), move |_, value| {
        let link = value.to_str().to_string();
        tell(&told, tab, News::AppLink((!link.is_empty()).then_some(link)));
    });
}

/// The Bek app a page leads to, which the browser opens itself rather
/// than WebKit downloading it: a component a person's click (or a form)
/// goes to, by its address; or whatever address a server answers with
/// one, by its type.
fn app_led_to(
    decision: &webkit::PolicyDecision,
    kind: webkit::PolicyDecisionType,
) -> Option<String> {
    match kind {
        webkit::PolicyDecisionType::NavigationAction => {
            let navigation = decision.downcast_ref::<webkit::NavigationPolicyDecision>()?;
            let action = navigation.navigation_action()?;
            let asked = matches!(
                action.navigation_type(),
                webkit::NavigationType::LinkClicked
                    | webkit::NavigationType::FormSubmitted
                    | webkit::NavigationType::FormResubmitted
            ) || action.is_user_gesture();
            let uri = action.request()?.uri()?;
            (asked && browser::address::is_app(&uri)).then(|| uri.into())
        }
        webkit::PolicyDecisionType::Response => {
            let answer = decision.downcast_ref::<webkit::ResponsePolicyDecision>()?;
            let response = answer.response()?;
            let wasm = response.mime_type().is_some_and(|kind| kind == WASM);
            (answer.is_main_frame_main_resource() && wasm).then(|| response.uri())?.map(Into::into)
        }
        _ => None,
    }
}

/// The address a link clicked with the middle button, or with Ctrl held,
/// goes to: one to open in a tab behind its page.
fn link_behind(decision: &webkit::PolicyDecision) -> Option<String> {
    let navigation = decision.downcast_ref::<webkit::NavigationPolicyDecision>()?;
    let action = navigation.navigation_action()?;
    let held = gdk::ModifierType::from_bits_truncate(action.modifiers());
    let behind = action.mouse_button() == gdk::BUTTON_MIDDLE
        || held.contains(gdk::ModifierType::CONTROL_MASK);
    let clicked = action.navigation_type() == webkit::NavigationType::LinkClicked;
    if !(clicked && behind) {
        return None;
    }
    action.request()?.uri().map(String::from)
}

/// What finding asks done in a tab's page.
pub fn find(shell: &Shell, effect: &Effect) {
    let tab = match effect {
        Effect::Find { tab, .. }
        | Effect::FindNext(tab)
        | Effect::FindPrevious(tab)
        | Effect::FindDone(tab) => *tab,
        _ => return,
    };
    let Some(finder) = shell.page(tab).and_then(|page| page.find_controller()) else {
        return;
    };
    match effect {
        Effect::Find { text, .. } => {
            let options = webkit::FindOptions::CASE_INSENSITIVE | webkit::FindOptions::WRAP_AROUND;
            finder.search(text, options.bits(), MOST_MATCHES);
        }
        Effect::FindNext(_) => finder.search_next(),
        Effect::FindPrevious(_) => finder.search_previous(),
        _ => finder.search_finish(),
    }
}

/// The page's developer tools opened, beside it.
pub fn inspect(page: &webkit::WebView) {
    if let Some(settings) = WebViewExt::settings(page) {
        settings.set_enable_developer_extras(true);
    }
    if let Some(inspector) = page.inspector() {
        inspector.show();
    }
}

/// A site's icon as straight RGBA, as the core keeps it.
fn picture(texture: &gdk::Texture) -> Option<Picture> {
    let mut downloader = gdk::TextureDownloader::new(texture);
    downloader.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (bytes, stride) = downloader.download_bytes();
    let (width, height) =
        (u32::try_from(texture.width()).ok()?, u32::try_from(texture.height()).ok()?);
    let row = width as usize * 4;
    let rows = bytes.chunks(stride).take(height as usize);
    let rgba: Vec<u8> = rows.flat_map(|line| line[..row.min(line.len())].iter().copied()).collect();
    (rgba.len() == row * height as usize).then_some(Picture { width, height, rgba })
}

pub fn tell(shell: &Weak<Shell>, tab: TabId, news: News) {
    if let Some(shell) = shell.upgrade() {
        shell.send(Event::Page { tab, news });
    }
}
