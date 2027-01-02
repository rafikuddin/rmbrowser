//! The Android side: the window, the web view and the event loop. What the pages and the bar mean is in `logic`.

use crate::logic::{
    backup::{Done, Job},
    App, Host,
};
use crate::rules;
use crate::state::State;
use jni::{
    objects::{JClass, JString},
    sys::jstring,
    JNIEnv,
};
use std::{borrow::Cow, cell::RefCell, ffi::CString, os::raw::c_char, rc::Rc, sync::Mutex};
use tao::{
    event::Event,
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::WindowBuilder,
};
use wry::{
    android_setup,
    http::{Request, Response},
    PageLoadEvent, WebView, WebViewBuilder, WebViewExtAndroid,
};

/// The pages of the browser (new tab, settings, history, ...): the same file the other versions use.
const PAGES_HTML: &str = include_str!("../../../ui/pages.html");
/// Settings > Legal information > Open source licenses (made by packaging/licenses.py).
const LICENSES_JS: &str = include_str!("../../../ui/licenses.js");
const LOGO_PNG: &[u8] = include_bytes!("../../../assets/mark-256.png");
/// The address bar, tab list and menu, drawn into every page. `__RM_TOKEN__` is replaced by the secret of this run.
const BAR_JS: &str = include_str!("../../ui/phone-bar.js");
/// The browser's words in other languages (a function), put into the toolbar and the pages where they say
/// `/*__RM_I18N__*/ null`.
const I18N_JS: &str = include_str!("../../../ui/i18n.js");
/// Reading mode and "Listen to this page": the same script as the other versions (a function), put into the bar's script where
/// it says `/*__RM_READER__*/ null`.
const READER_JS: &str = include_str!("../../../ui/reader.js");
/// The add-ons (ad, tracker and pop-up blocker, cookie banners, dark pages, text size): the same script the other versions
/// use, in its "live" mode. The web view takes its start-up scripts once, so the switches are also sent to every page.
const ADDONS_JS: &str = include_str!("../../../ui/addons.js");
const CLAUDE_USAGE_JS: &str = include_str!("../../../ui/claudeusage.js");
/// The Download button on videos. See ui/video.js.
const VIDEO_JS: &str = include_str!("../../../ui/video.js");
/// Says where a page's logo is, for the list of tabs.
const FAVICON_JS: &str = include_str!("../../../ui/favicon.js");
const BLOCKLIST: &str = include_str!("../../../ui/blocklist.txt");

/// What the web view tells the main thread.
enum Ev {
    /// A message from a page: the address of the page and the text.
    Ipc(String, String),
    /// A page started (true) or finished (false) loading: its address.
    Page(bool, String),
    /// The title of the page.
    Title(String),
    /// Something `Bridge.java` tells the browser.
    Android(String),
    /// Network work has something to report.
    Done(Done),
}

/// The way from Java into the event loop.
static PROXY: Mutex<Option<EventLoopProxy<Ev>>> = Mutex::new(None);

/// `Bridge.autofillScript()`: the script Java puts at the start of every web page.
#[no_mangle]
pub extern "system" fn Java_app_rmbrowser_phone_Bridge_autofillScript(env: JNIEnv, _class: JClass) -> jstring {
    match env.new_string(crate::logic::autofill::page_script()) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// `Bridge.event(String)`: what the Java side tells the program.
/// `AdBlock.java` asks, on one of the web view's threads, whether a request is to be stopped.
#[no_mangle]
pub extern "system" fn Java_app_rmbrowser_phone_AdBlock_blocked(
    mut env: JNIEnv,
    _class: JClass,
    address: JString,
    page: JString,
    navigation: jni::sys::jboolean,
    by_itself: jni::sys::jboolean,
) -> jni::sys::jboolean {
    let Ok(address) = env.get_string(&address).map(String::from) else { return 0 };
    let page = env.get_string(&page).map(String::from).unwrap_or_default();
    crate::adblock::blocked(&address, &page, navigation != 0, by_itself != 0).into()
}

#[no_mangle]
pub extern "system" fn Java_app_rmbrowser_phone_Bridge_event(mut env: JNIEnv, _class: JClass, json: JString) {
    let text: String = match env.get_string(&json) {
        Ok(s) => s.into(),
        Err(_) => return,
    };
    if let Some(p) = PROXY.lock().ok().and_then(|g| g.clone()) {
        let _ = p.send_event(Ev::Android(text));
    }
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
}

/// A line in the phone's log (adb logcat -s RMBrowser). 4 is info, 6 is error.
fn log(prio: i32, msg: &str) {
    let tag = CString::new("RMBrowser").unwrap_or_default();
    let text = CString::new(msg.replace('\0', " ")).unwrap_or_default();
    unsafe {
        __android_log_write(prio, tag.as_ptr(), text.as_ptr());
    }
}

fn serve(req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let (kind, body): (&str, &'static [u8]) = match req.uri().path() {
        "/logo.png" => ("image/png", LOGO_PNG),
        "/licenses.js" => ("text/javascript; charset=utf-8", LICENSES_JS.as_bytes()),
        // newtab, settings, history, bookmarks, ...
        _ => ("text/html; charset=utf-8", PAGES_HTML.as_bytes()),
    };
    // the pages get the secret that their commands need; no web page can read them, or put them in a frame
    let body = if body.as_ptr() == PAGES_HTML.as_ptr() {
        let html = PAGES_HTML.replace("__RM_PAGE_TOKEN__", rules::page_token());
        Cow::Owned(html.replace("/*__RM_I18N__*/ null", &format!("({I18N_JS}\n)")).into_bytes())
    } else {
        Cow::Borrowed(body)
    };
    Response::builder()
        .header("Content-Type", kind)
        .header("X-Frame-Options", "DENY")
        .header("Cross-Origin-Resource-Policy", "same-origin")
        .body(body)
        .unwrap()
}

/// The web view, as the logic reaches it. It is put in the cell once it exists.
struct WebHost {
    view: Rc<RefCell<Option<WebView>>>,
}

impl Host for WebHost {
    fn eval(&self, js: &str) {
        if let Some(v) = self.view.borrow().as_ref() {
            if let Err(e) = v.evaluate_script(js) {
                log(6, &format!("evaluate_script failed: {e}"));
            }
        }
    }

    fn load(&self, url: &str) {
        if let Some(v) = self.view.borrow().as_ref() {
            if let Err(e) = v.load_url(url) {
                log(6, &format!("load_url failed: {e}"));
            }
        }
    }

    fn spawn(&self, job: Job) {
        let Some(proxy) = PROXY.lock().ok().and_then(|g| g.clone()) else { return };
        std::thread::spawn(move || {
            job(&|done| {
                let _ = proxy.send_event(Ev::Done(done));
            })
        });
    }

    fn android(&self, json: &str) {
        let json = json.to_string();
        if let Some(v) = self.view.borrow().as_ref() {
            // runs on the Java thread of the activity: MainActivity.rmRun takes the request
            v.handle().exec(move |env, activity, _webview| {
                let done = env.new_string(&json).and_then(|s| {
                    env.call_method(activity, "rmRun", "(Ljava/lang/String;)V", &[(&s).into()]).map(|_| ())
                });
                if done.is_err() {
                    let _ = env.exception_describe();
                    let _ = env.exception_clear();
                }
            });
        }
    }
}

fn run() {
    std::panic::set_hook(Box::new(|info| log(6, &format!("panic: {info}"))));
    log(4, "starting");

    let state = State::load().0;
    // The secret of this run: the bar's script has it, web pages do not (see logic::App::on_ipc).
    let token = format!("{:032x}", rand::random::<u128>());

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    if let Ok(mut g) = PROXY.lock() {
        *g = Some(proxy.clone());
    }
    let window = WindowBuilder::new().with_title("RM Browser").build(&event_loop).expect("could not create the window");

    let cell: Rc<RefCell<Option<WebView>>> = Rc::new(RefCell::new(None));
    let mut app = App::new(WebHost { view: cell.clone() }, state, &token);
    let start = app.start_url();

    // the panel's copy of the toolbar script has no secret in it and no page around it
    let i18n = format!("({I18N_JS}\n)");
    let panel_js = BAR_JS.replace("/*__RM_I18N__*/ null", &i18n);
    let panel_html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         </head><body style=\"margin:0;background:transparent\"><script>window.__RM_NATIVE_BAR=true;window.__RM_PANEL=true;\n{panel_js}\n</script></body></html>"
    );
    let bar_js = BAR_JS
        .replace("/*__RM_READER__*/ null", &format!("({READER_JS}\n)"))
        .replace("/*__RM_I18N__*/ null", &i18n)
        .replace("__RM_TOKEN__", &token);
    // the top bar is a view of its own above the page (Panel.java), so a page's copy of the script draws no bar
    let bar_js = format!("window.__RM_NATIVE_BAR=true;\n{bar_js}");
    let addons_js = format!(
        "window.__RM_CFG={};window.__RM_LIST={};\n{}\n;{}",
        app.addon_cfg(),
        rules::json_string(BLOCKLIST),
        ADDONS_JS,
        CLAUDE_USAGE_JS
    );
    let video_js = format!("window.__RM_VID={};\n{}", app.video_cfg(), VIDEO_JS);
    let (p_ipc, p_page, p_title) = (proxy.clone(), proxy.clone(), proxy.clone());
    let webview = WebViewBuilder::new()
        .with_url(start)
        .with_custom_protocol("app".into(), |_, req| serve(&req))
        .with_initialization_script(bar_js.as_str())
        .with_initialization_script(addons_js.as_str())
        .with_initialization_script(FAVICON_JS)
        // in frames too: many videos are embedded players
        .with_initialization_script_for_main_only(video_js.as_str(), false)
        .with_ipc_handler(move |req: Request<String>| {
            let from = req.uri().to_string();
            let _ = p_ipc.send_event(Ev::Ipc(from, req.into_body()));
        })
        .with_document_title_changed_handler(move |t| {
            let _ = p_title.send_event(Ev::Title(t));
        })
        .with_on_page_load_handler(move |event: PageLoadEvent, url: String| {
            let _ = p_page.send_event(Ev::Page(matches!(event, PageLoadEvent::Started), url));
        })
        .build(&window)
        .expect("could not create the web view");
    *cell.borrow_mut() = Some(webview);
    log(4, "web view created");
    app.start_phone();
    app.load_panel(&panel_html);

    let keep = window;
    event_loop.run(move |event, _, control_flow| {
        let _ = &keep;
        *control_flow = ControlFlow::Wait;
        if let Event::UserEvent(ev) = event {
            match ev {
                Ev::Ipc(from, body) => app.on_ipc(&from, &body),
                Ev::Page(started, url) => {
                    // only the browser's own pages are written to the log, never the addresses of web pages
                    if rules::is_internal(&url) {
                        log(4, &format!("page {} {url}", if started { "started" } else { "finished" }));
                    }
                    app.on_page_load(started, &url)
                }
                Ev::Title(t) => app.on_title(&t),
                Ev::Android(json) => app.on_android(&json),
                Ev::Done(done) => app.on_done(done),
            }
        }
    });
}

/// Runs `f`; a panic ends the program (it cannot go on through the Java code that called it).
fn stop_unwind<F: FnOnce() -> T, T>(f: F) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(t) => t,
        Err(_) => {
            log(6, "the program stopped after a panic");
            std::process::abort()
        }
    }
}

fn root() {
    stop_unwind(run);
}

/// Never called: the lines inside make the functions that the Kotlin code of wry calls (Java_app_rmbrowser_phone_Rust_...).
/// The names must match the package of the Kotlin files (WRY_ANDROID_PACKAGE) and the library name (WRY_ANDROID_LIBRARY).
#[no_mangle]
#[inline(never)]
pub extern "C" fn start_app() {
    // The third name is the Kotlin object that wry 0.55 and later generate ("Rust"), not the activity.
    tao::android_binding!(app_rmbrowser, phone, Rust, android_setup, root, tao);
    wry::android_binding!(app_rmbrowser, phone, wry);
}
