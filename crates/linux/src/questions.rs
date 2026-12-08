//! What sites ask, kept until the person answers in the bar's row: a
//! permission (camera, microphone, screen, location, notifications), or to
//! open a site whose certificate is not trusted. A refused certificate
//! leaves the browser's own page saying why.

use std::rc::{Rc, Weak};

use browser::News;
use browser::error_page;
use browser::prompts::Permission;
use browser::tabs::TabId;
use gtk::gio;
use webkit::prelude::*;

use crate::pages::tell;
use crate::shell::Shell;

/// A question waiting for its answer.
pub enum Question {
    Permission(webkit::PermissionRequest),
    /// To trust `certificate` for `host`, and open `uri` in `page` then.
    Certificate {
        page: webkit::WebView,
        certificate: gio::TlsCertificate,
        host: String,
        uri: String,
    },
}

/// The questions `page` asks, kept in `shell` and told to the core.
pub fn listen(shell: &Weak<Shell>, tab: TabId, page: &webkit::WebView) {
    let told = shell.clone();
    page.connect_permission_request(move |_, request| {
        let Some(shell) = told.upgrade() else {
            return false;
        };
        let id = shell.number();
        let permission = permission(request);
        shell.questions.borrow_mut().insert(id, Question::Permission(request.clone()));
        tell(&told, tab, News::Asks { id, permission });
        true
    });
    let told = shell.clone();
    page.connect_load_failed_with_tls_errors(move |page, uri, certificate, _| {
        let Some(shell) = told.upgrade() else {
            return false;
        };
        let id = shell.number();
        let host = gtk::glib::Uri::parse(uri, gtk::glib::UriFlags::NONE)
            .ok()
            .and_then(|parsed| parsed.host())
            .map(String::from)
            .unwrap_or_default();
        let (page, certificate) = (page.clone(), certificate.clone());
        page.load_alternate_html(
            &error_page::untrusted(uri, crate::pages::language(&told)),
            uri,
            None,
        );
        let question = Question::Certificate { page, certificate, host, uri: uri.to_owned() };
        shell.questions.borrow_mut().insert(id, question);
        tell(&told, tab, News::Untrusted { id, uri: uri.to_owned() });
        true
    });
}

/// Question `id` answered.
pub fn answer(shell: &Rc<Shell>, id: u64, allow: bool) {
    let question = shell.questions.borrow_mut().remove(&id);
    match question {
        Some(Question::Permission(request)) if allow => request.allow(),
        Some(Question::Permission(request)) => request.deny(),
        Some(Question::Certificate { page, certificate, host, uri }) if allow => {
            if let Some(session) = page.network_session() {
                session.allow_tls_certificate_for_host(&certificate, &host);
            }
            page.load_uri(&uri);
        }
        Some(Question::Certificate { .. }) | None => {}
    }
}

/// What a permission request asks for, in the core's words.
fn permission(request: &webkit::PermissionRequest) -> Permission {
    if let Some(media) = request.downcast_ref::<webkit::UserMediaPermissionRequest>() {
        return match (media.is_for_video_device(), media.is_for_audio_device()) {
            (true, true) => Permission::CameraAndMicrophone,
            (true, false) => Permission::Camera,
            (false, true) => Permission::Microphone,
            // Neither camera nor microphone: the screen, shared.
            (false, false) => Permission::Screen,
        };
    }
    if request.is::<webkit::GeolocationPermissionRequest>() {
        Permission::Location
    } else if request.is::<webkit::NotificationPermissionRequest>() {
        Permission::Notifications
    } else {
        Permission::Other
    }
}
