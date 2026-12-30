//! Puts the Site settings (sites.rs) in front of a web view. Each system does this differently:
//! Windows (WebView2) and Linux (WebKitGTK) can handle location, camera, microphone and notifications; macOS
//! (WebKit) only lets an app decide about the camera and microphone.

use std::sync::{Arc, Mutex};

use tao::event_loop::EventLoopProxy;
use wry::{WebView, WebViewBuilder};

#[cfg(any(target_os = "linux", target_os = "windows"))]
use crate::sites;
use crate::sites::{Rules, Verdict};
use crate::UserEvent;

pub type SharedRules = Arc<Mutex<Rules>>;
/// The address the tab is showing (only needed where the web view does not say who is asking).
pub type PageAddress = Arc<Mutex<String>>;

fn verdict(rules: &SharedRules, page: &str, origin: &str, perms: &[usize]) -> Verdict {
    rules.lock().unwrap_or_else(|e| e.into_inner()).verdict_all(page, origin, perms)
}

/// macOS has to be told before the web view is made. Without this it would give any site the camera and microphone.
#[cfg(target_os = "macos")]
pub fn before_build<'a>(builder: WebViewBuilder<'a>, rules: SharedRules, page: PageAddress) -> WebViewBuilder<'a> {
    use wry::{PermissionKind, PermissionResponse};
    builder.with_permission_handler(move |kind| {
        let perm = match kind {
            PermissionKind::Camera => crate::sites::CAMERA,
            PermissionKind::Microphone => crate::sites::MICROPHONE,
            _ => return PermissionResponse::Default,
        };
        let address = page.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match verdict(&rules, &address, &address, &[perm]) {
            Verdict::Allow => PermissionResponse::Allow,
            Verdict::Deny => PermissionResponse::Deny,
            // macOS asks the person itself.
            Verdict::Ask => PermissionResponse::Default,
        }
    })
}
#[cfg(not(target_os = "macos"))]
pub fn before_build<'a>(builder: WebViewBuilder<'a>, _rules: SharedRules, _page: PageAddress) -> WebViewBuilder<'a> {
    builder
}

/// Windows: hosts whose certificate was refused in this run. WebView2 lets the person go on anyway, and the site
/// menu must not call such a page secure.
static BAD_CERTIFICATES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The host part of an address, without a name or a port.
fn host_in(address: &str) -> Option<&str> {
    let rest = address.split_once("://")?.1.split(['/', '?', '#']).next()?;
    let host = rest.rsplit('@').next()?;
    let host = match host.rfind(':') {
        Some(at) if host[at + 1..].bytes().all(|b| b.is_ascii_digit()) => &host[..at],
        _ => host,
    };
    (!host.is_empty()).then_some(host)
}

/// True when this address is on a host whose certificate was refused.
pub fn bad_certificate(address: &str) -> bool {
    let bad = BAD_CERTIFICATES.lock().unwrap_or_else(|e| e.into_inner());
    host_in(address).is_some_and(|host| bad.iter().any(|b| b.eq_ignore_ascii_case(host)))
}

#[cfg(target_os = "windows")]
fn note_certificates(core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2) {
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, ServerCertificateErrorDetectedEventHandler};
    use windows_core::{Interface, PWSTR};

    let Ok(core) = core.cast::<ICoreWebView2_14>() else { return };
    let handler = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut text = PWSTR::null();
        unsafe { args.RequestUri(&mut text)? };
        let address = take_pwstr(text);
        if let Some(host) = host_in(&address) {
            let mut bad = BAD_CERTIFICATES.lock().unwrap_or_else(|e| e.into_inner());
            if bad.len() < 500 && !bad.iter().any(|b| b == host) {
                bad.push(host.to_string());
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = core.add_ServerCertificateErrorDetected(&handler, &mut token);
    }
}

/// A question about notifications that is on the screen, waiting for its answer. RM Browser asks it itself, in a
/// bubble under the address bar (browser.rs, "show_note").
#[cfg(target_os = "windows")]
struct Waiting {
    args: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs,
    deferral: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral,
    site: String,
    private: bool,
}
#[cfg(target_os = "linux")]
struct Waiting {
    request: webkit2gtk::PermissionRequest,
    site: String,
    private: bool,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
thread_local! {
    /// One question at a time: a page cannot pile them on top of each other.
    static WAITING: std::cell::RefCell<Option<(u64, Waiting)>> = const { std::cell::RefCell::new(None) };
    static QUESTIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Keeps the question until it is answered, and returns its number.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn hold(waiting: Waiting) -> u64 {
    let question = QUESTIONS.with(|q| {
        q.set(q.get() + 1);
        q.get()
    });
    WAITING.with(|w| *w.borrow_mut() = Some((question, waiting)));
    question
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn take(question: u64) -> Option<Waiting> {
    WAITING.with(|w| {
        let mut w = w.borrow_mut();
        if w.as_ref().is_some_and(|(n, _)| *n == question) {
            w.take().map(|(_, waiting)| waiting)
        } else {
            None
        }
    })
}

/// The person answered (None: closed without choosing). Returns what is to be remembered in the Site settings.
#[cfg(target_os = "windows")]
pub fn answer(question: u64, allow: Option<bool>) -> Option<(String, bool)> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    let waiting = take(question)?;
    unsafe {
        if let Some(allow) = allow {
            let state =
                if allow { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY };
            let _ = waiting.args.SetState(state);
        }
        let _ = waiting.deferral.Complete();
    }
    match allow {
        Some(allow) if !waiting.private => Some((waiting.site, allow)),
        _ => None,
    }
}
#[cfg(target_os = "linux")]
pub fn answer(question: u64, allow: Option<bool>) -> Option<(String, bool)> {
    use webkit2gtk::PermissionRequestExt;
    let waiting = take(question)?;
    // closing the question is "no" for now; only a button is remembered
    if allow == Some(true) {
        waiting.request.allow();
    } else {
        waiting.request.deny();
    }
    match allow {
        Some(allow) if !waiting.private => Some((waiting.site, allow)),
        _ => None,
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn answer(_question: u64, _allow: Option<bool>) -> Option<(String, bool)> {
    None
}

/// WebView2 says who is asking. For location, camera and microphone "Ask first" is WebView2's own question, and
/// nothing is kept in the web view's profile. Notifications are different: a page reads `Notification.permission`
/// from the profile, so the profile is set from the Site settings each time a page is opened.
#[cfg(target_os = "windows")]
pub fn after_build(
    view: &WebView,
    rules: SharedRules,
    private: bool,
    tab: Option<u32>,
    proxy: EventLoopProxy<UserEvent>,
) {
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, PermissionRequestedEventHandler};
    use windows_core::{Interface, PWSTR};
    use wry::WebViewExtWindows;

    let core = view.webview();
    notifications_from_settings(&core, rules.clone());
    note_certificates(&core);
    let handler = PermissionRequestedEventHandler::create(Box::new(move |sender, args| {
        let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
        unsafe {
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut kind)?;
            let perm = match kind {
                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => crate::sites::LOCATION,
                COREWEBVIEW2_PERMISSION_KIND_CAMERA => crate::sites::CAMERA,
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => crate::sites::MICROPHONE,
                COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => crate::sites::NOTIFICATIONS,
                _ => return Ok(()),
            };
            // Older WebView2 runtimes cannot be told not to remember: they keep their own answer then.
            if kind != COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
                if let Ok(args3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                    let _ = args3.SetSavesInProfile(false);
                }
            }
            let mut text = PWSTR::null();
            args.Uri(&mut text)?;
            let origin = take_pwstr(text);
            let mut text = PWSTR::null();
            sender.Source(&mut text)?;
            let page = take_pwstr(text);
            match verdict(&rules, &page, &origin, &[perm]) {
                Verdict::Allow => args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?,
                Verdict::Deny => args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?,
                Verdict::Ask if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => {
                    let busy = WAITING.with(|w| w.borrow().is_some());
                    if let (false, Some(site)) = (busy, sites::site_of(&origin)) {
                        let waiting =
                            Waiting { args: args.clone(), deferral: args.GetDeferral()?, site: site.clone(), private };
                        let question = hold(waiting);
                        let _ = proxy.send_event(UserEvent::NotificationAsk(question, tab, site));
                    }
                }
                Verdict::Ask => {}
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = core.add_PermissionRequested(&handler, &mut token);
    }
}

/// Sets what `Notification.permission` says for the page being opened to what the Site settings say.
#[cfg(target_os = "windows")]
fn notifications_from_settings(
    core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    rules: SharedRules,
) {
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler};
    use windows_core::{Interface, HSTRING, PWSTR};

    let handler = NavigationStartingEventHandler::create(Box::new(move |sender, args| {
        let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
        unsafe {
            let mut text = PWSTR::null();
            args.Uri(&mut text)?;
            let address = take_pwstr(text);
            if sites::site_of(&address).is_none() {
                return Ok(());
            }
            let state = match verdict(&rules, &address, &address, &[sites::NOTIFICATIONS]) {
                Verdict::Allow => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                Verdict::Deny => COREWEBVIEW2_PERMISSION_STATE_DENY,
                Verdict::Ask => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
            };
            // older runtimes have no way to set this; they keep their own answer
            if let Ok(profile) = sender.cast::<ICoreWebView2_13>().and_then(|c| c.Profile()) {
                if let Ok(profile) = profile.cast::<ICoreWebView2Profile4>() {
                    let _ = profile.SetPermissionState(
                        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
                        &HSTRING::from(address),
                        state,
                        None::<&ICoreWebView2SetPermissionStateCompletedHandler>,
                    );
                }
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = core.add_NavigationStarting(&handler, &mut token);
    }
}

/// Linux: WebKitGTK waits for an answer, so RM Browser asks in a window of its own.
#[cfg(target_os = "linux")]
pub fn after_build(
    view: &WebView,
    rules: SharedRules,
    private: bool,
    tab: Option<u32>,
    proxy: EventLoopProxy<UserEvent>,
) {
    use gtk::glib::Cast;
    use gtk::prelude::*;
    use webkit2gtk::{
        GeolocationPermissionRequest, NotificationPermissionRequest, PermissionRequestExt, SettingsExt,
        UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt,
    };
    use wry::WebViewExtUnix;

    thread_local! {
        /// One question at a time: a page cannot pile windows on top of each other.
        static ASKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    let web = view.webview();
    // Camera and microphone are switched off in WebKitGTK unless asked for.
    if let Some(settings) = WebViewExt::settings(&web) {
        settings.set_enable_media_stream(true);
    }
    web.connect_permission_request(move |web, request| {
        let perms: Vec<usize> = if request.is::<GeolocationPermissionRequest>() {
            vec![sites::LOCATION]
        } else if request.is::<NotificationPermissionRequest>() {
            vec![sites::NOTIFICATIONS]
        } else if let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() {
            // Neither of the two means screen sharing, which is refused (the empty list).
            [(media.is_for_video_device(), sites::CAMERA), (media.is_for_audio_device(), sites::MICROPHONE)]
                .into_iter()
                .filter_map(|(wanted, perm)| wanted.then_some(perm))
                .collect()
        } else {
            return false; // everything else keeps WebKitGTK's own answer, which is no
        };
        let page = web.uri().map(|u| u.to_string()).unwrap_or_default();
        match verdict(&rules, &page, &page, &perms) {
            Verdict::Allow => request.allow(),
            Verdict::Deny => request.deny(),
            Verdict::Ask => {
                let Some(site) = sites::site_of(&page) else {
                    request.deny();
                    return true;
                };
                // Notifications are asked in the browser's own bubble, which waits for the tab to be in front.
                if request.is::<NotificationPermissionRequest>() {
                    if WAITING.with(|w| w.borrow().is_some()) {
                        request.deny();
                    } else {
                        let waiting = Waiting { request: request.clone(), site: site.clone(), private };
                        let question = hold(waiting);
                        let _ = proxy.send_event(UserEvent::NotificationAsk(question, tab, site));
                    }
                    return true;
                }
                // Only the tab in front may ask.
                if !web.is_mapped() || ASKING.with(|a| a.replace(true)) {
                    request.deny();
                    return true;
                }
                let window = web.toplevel().and_then(|w| w.downcast::<gtk::Window>().ok());
                let question = gtk::MessageDialog::new(
                    window.as_ref(),
                    gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
                    gtk::MessageType::Question,
                    gtk::ButtonsType::None,
                    &format!("{site} wants to {}.", sites::wants(&perms)),
                );
                question.set_title("RM Browser");
                question.add_button("Block", gtk::ResponseType::Reject);
                question.add_button("Allow", gtk::ResponseType::Accept);
                let remember = gtk::CheckButton::with_label("Remember my choice for this site");
                remember.set_active(true);
                if !private {
                    if let Ok(area) = question.message_area().downcast::<gtk::Box>() {
                        area.add(&remember);
                        remember.show();
                    }
                }
                let request = request.clone();
                let (proxy, perms) = (proxy.clone(), perms.clone());
                question.connect_response(move |question, response| {
                    let allow = response == gtk::ResponseType::Accept;
                    if allow {
                        request.allow();
                    } else {
                        request.deny();
                    }
                    // Closing the window is "no" for now; only a button is remembered.
                    let chosen = allow || response == gtk::ResponseType::Reject;
                    if chosen && !private && remember.is_active() {
                        let _ = proxy.send_event(UserEvent::SiteAnswer(site.clone(), perms.clone(), allow));
                    }
                    ASKING.with(|a| a.set(false));
                    question.close();
                });
                question.show();
            }
        }
        true
    });
}

/// macOS was set up before the web view was made.
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn after_build(
    _view: &WebView,
    _rules: SharedRules,
    _private: bool,
    _tab: Option<u32>,
    _proxy: EventLoopProxy<UserEvent>,
) {
}
