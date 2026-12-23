//! Puts the Site settings (sites.rs) in front of a web view. Each system does this differently:
//! Windows (WebView2) and Linux (WebKitGTK) can handle location, camera, microphone and notifications; macOS
//! (WebKit) only lets an app decide about the camera and microphone.

use std::sync::{Arc, Mutex};

use tao::event_loop::EventLoopProxy;
use wry::{WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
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

/// Windows: WebView2 says who is asking. "Ask first" is WebView2's own question. Nothing is kept in the web view's
/// profile, so that the Site settings here stay the only memory.
#[cfg(target_os = "windows")]
pub fn after_build(view: &WebView, rules: SharedRules, _private: bool, _proxy: EventLoopProxy<UserEvent>) {
    use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, PermissionRequestedEventHandler};
    use windows_core::{Interface, PWSTR};
    use wry::WebViewExtWindows;

    let core = view.webview();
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
            if let Ok(args3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                let _ = args3.SetSavesInProfile(false);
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

/// Linux: WebKitGTK waits for an answer, so RM Browser asks in a window of its own.
#[cfg(target_os = "linux")]
pub fn after_build(view: &WebView, rules: SharedRules, private: bool, proxy: EventLoopProxy<UserEvent>) {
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
pub fn after_build(_view: &WebView, _rules: SharedRules, _private: bool, _proxy: EventLoopProxy<UserEvent>) {}
