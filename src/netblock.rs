//! Stops requests for ads and trackers before they are sent (Windows; the lists and the rules are in adblock.rs).
//! The script in the page (ui/addons.js) can only hide or remove what is already there; this stops the ad scripts and
//! frames themselves, the ones that open ad tabs among them. The other computers do not have this.

#[cfg(not(windows))]
pub fn watch(_view: &wry::WebView) {}

#[cfg(windows)]
pub use windows::watch;

#[cfg(windows)]
mod windows {
    use crate::adblock;
    use std::cell::RefCell;
    use std::rc::Rc;
    use webview2_com::{
        take_pwstr, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler,
        WebResourceRequestedEventHandler,
    };
    use windows_core::{w, Interface, PWSTR};
    use wry::{WebView, WebViewExtWindows};

    fn without_fragment(u: &str) -> &str {
        u.split('#').next().unwrap_or(u)
    }

    pub fn watch(view: &WebView) {
        let core = view.webview();
        // where the tab itself is going: that request is left to the navigation handler (see browser.rs), so that a
        // site the person asks for still opens
        let going: Rc<RefCell<String>> = Rc::default();
        let set = going.clone();
        let starting = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut text = PWSTR::null();
            unsafe { args.Uri(&mut text)? };
            *set.borrow_mut() = without_fragment(&take_pwstr(text)).to_string();
            Ok(())
        }));
        let asked = WebResourceRequestedEventHandler::create(Box::new(move |core, args| {
            let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
            unsafe {
                let mut text = PWSTR::null();
                args.Request()?.Uri(&mut text)?;
                let address = take_pwstr(text);
                if without_fragment(&address) == going.borrow().as_str() {
                    return Ok(());
                }
                let mut text = PWSTR::null();
                core.Source(&mut text)?;
                if adblock::blocked(&address, &take_pwstr(text), false, false) {
                    let env = core.cast::<ICoreWebView2_2>()?.Environment()?;
                    let no = env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?;
                    args.SetResponse(&no)?;
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = core.add_NavigationStarting(&starting, &mut token);
            // newer versions can also be asked about frames of other sites
            match core.cast::<ICoreWebView2_22>() {
                Ok(newer) => {
                    let _ = newer.AddWebResourceRequestedFilterWithRequestSourceKinds(
                        w!("*"),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
                    );
                }
                Err(_) => {
                    let _ = core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
                }
            }
            let _ = core.add_WebResourceRequested(&asked, &mut token);
        }
    }
}
