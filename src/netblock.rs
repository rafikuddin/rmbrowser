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
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use webview2_com::{
        take_pwstr, ContentLoadingEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler,
        WebResourceRequestedEventHandler,
    };
    use windows_core::{w, Interface, PWSTR};
    use wry::{WebView, WebViewExtWindows};

    fn without_fragment(u: &str) -> &str {
        u.split('#').next().unwrap_or(u)
    }

    /// Turns the question about every request on or off. Asking has a cost: each request waits for the answer.
    unsafe fn ask(core: &ICoreWebView2, on: bool) {
        // newer versions can also be asked about frames of other sites
        if let Ok(newer) = core.cast::<ICoreWebView2_22>() {
            let (context, kinds) = (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT);
            let _ = if on {
                newer.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), context, kinds)
            } else {
                newer.RemoveWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), context, kinds)
            };
        } else if on {
            let _ = core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        } else {
            let _ = core.RemoveWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        }
    }

    pub fn watch(view: &WebView) {
        let core = view.webview();
        // where the tab itself is going: that request is left to the navigation handler (see browser.rs), so that a
        // site the person asks for still opens
        let going: Rc<RefCell<String>> = Rc::default();
        let set = going.clone();
        let asking: Rc<Cell<bool>> = Rc::new(Cell::new(true));
        let turn_on = asking.clone();
        let starting = NavigationStartingEventHandler::create(Box::new(move |core, args| {
            let Some(args) = args else { return Ok(()) };
            let mut text = PWSTR::null();
            unsafe { args.Uri(&mut text)? };
            let address = take_pwstr(text);
            *set.borrow_mut() = without_fragment(&address).to_string();
            // on again before the next page asks for anything
            if let Some(core) = core {
                if !turn_on.get() && adblock::wanted(&address) {
                    turn_on.set(true);
                    unsafe { ask(&core, true) };
                }
            }
            Ok(())
        }));
        // off only once the new page is really there: a navigation that is stopped leaves the old page as it was
        let turn_off = asking.clone();
        let loading = ContentLoadingEventHandler::create(Box::new(move |core, _| {
            let Some(core) = core else { return Ok(()) };
            let mut text = PWSTR::null();
            unsafe { core.Source(&mut text)? };
            if turn_off.get() && !adblock::wanted(&take_pwstr(text)) {
                turn_off.set(false);
                unsafe { ask(&core, false) };
            }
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
            let _ = core.add_ContentLoading(&loading, &mut token);
            ask(&core, true);
            let _ = core.add_WebResourceRequested(&asked, &mut token);
        }
    }
}
