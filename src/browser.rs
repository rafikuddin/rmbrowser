//! The browser itself: window layout, tabs, and the bridge between web views and Rust.

use crate::{
    adblock, ask,
    cloud::{self, Payload},
    defaultbrowser, dialogs, dlctl, favicon, files, hls, launch, netblock,
    oauth::{self, Provider},
    pagetools, passwords, pdffile, permissions, secrets, sites,
    state::{now_human, now_iso, DownloadItem, Settings, State},
    suggest, thumb, translate,
    update::{self, Status},
    vault, video, videolink, UserEvent,
};
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tao::{
    event_loop::EventLoopProxy,
    window::{ResizeDirection, Window},
};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    http::{Request, Response},
    NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder,
};

const CHROME_HTML: &str = include_str!("../ui/chrome.html");
const MENU_HTML: &str = include_str!("../ui/menu.html");
const ASK_HTML: &str = include_str!("../ui/ask.html");
/// The menu for selected text, and the script that asks for it.
const SOURCE_HTML: &str = include_str!("../ui/source.html");
const QR_HTML: &str = include_str!("../ui/qr.html");
const CARD_HTML: &str = include_str!("../ui/card.html");
const CONTEXT_HTML: &str = include_str!("../ui/context.html");
const SELMENU_JS: &str = include_str!("../ui/selmenu.js");
const READER_JS: &str = include_str!("../ui/reader.js");
const SEL_PREFIX: &str = "rmsel:";
const FAVICON_JS: &str = include_str!("../ui/favicon.js");
const TABSEARCH_HTML: &str = include_str!("../ui/tabsearch.html");
const BUBBLE_HTML: &str = include_str!("../ui/bubble.html");
const PAGES_HTML: &str = include_str!("../ui/pages.html");
/// Settings > Legal information > Open source licenses (made by packaging/licenses.py).
const LICENSES_JS: &str = include_str!("../ui/licenses.js");
const LOGO_PNG: &[u8] = include_bytes!("../assets/mark-256.png");
/// The built-in add-ons (ad blocker and the others) run inside every web page. See ui/addons.js.
const ADDONS_JS: &str = include_str!("../ui/addons.js");
/// The Claude usage tracker: does nothing anywhere but on claude.ai.
const CLAUDE_USAGE_JS: &str = include_str!("../ui/claudeusage.js");
/// The Download button on videos. See ui/video.js.
const VIDEO_JS: &str = include_str!("../ui/video.js");
/// Finds login and address fields in every page and fills them when the browser asks. See ui/autofill.js.
const AUTOFILL_JS: &str = include_str!("../ui/autofill.js");
const LANG_JS: &str = include_str!("../ui/lang.js");
/// The browser's own words in other languages (a function), for its pages, toolbar and menus.
const I18N_JS: &str = include_str!("../ui/i18n.js");
/// The chosen language ("" follows the device), for the views that are served after it was chosen.
static UI_LANG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// "Light", "Dark" or anything else for the system's colours, for the PDF editor, which is told nothing else.
static UI_THEME: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// What the PDF editor's page sends about files.
const PDF_PREFIX: &str = "rmpdf:";
/// The PDF editor may run its own scripts and show what it makes itself; it can ask no server for anything. What it
/// may fetch is its own origin: its files and the PDF files the person opened (see pdffile.rs).
const PDF_POLICY: &str = "default-src 'none'; script-src 'self'; worker-src 'self'; style-src 'self' 'unsafe-inline'; \
     img-src 'self' blob: data:; font-src data: blob:; connect-src 'self'; frame-src 'none'; frame-ancestors 'none'; \
     form-action 'none'; base-uri 'none'";
const PAGETR_JS: &str = include_str!("../ui/pagetr.js");
/// The browser's own list of suggestions and its "save this password?" box (drawn outside the page).
const PWPOPUP_HTML: &str = include_str!("../ui/pwpopup.html");
/// The list of suggestions under the address bar (drawn outside the toolbar, which is only a bar high).
const OMNIBOX_HTML: &str = include_str!("../ui/omnibox.html");

/// The sign-in pages of Microsoft. The add-ons never run on them: an ad, tracker or pop-up blocker, a cookie-banner
/// hider or dark colours must not be able to break a sign-in or hide its consent screen.
const AUTH_HOSTS: [&str; 4] =
    ["login.microsoftonline.com", "login.live.com", "account.live.com", "login.microsoft.com"];
const BLOCKLIST: &str = include_str!("../ui/blocklist.txt");

/// A "Continue with Google" (or Apple, Microsoft, GitHub, Facebook) window hands its answer back to the page that
/// opened it, so it has to stay a window: made into a tab, the page is told that nothing opened and the sign-in fails.
/// `page` is the address of the page that asks.
fn sign_in_popup(address: &str, page: &str) -> bool {
    // some pages open an empty window first and send it to the sign-in page afterwards
    if address.is_empty() || address == "about:blank" {
        return url::Url::parse(page).is_ok_and(|p| p.scheme() == "https" && p.host_str() == Some("claude.ai"));
    }
    let Ok(u) = url::Url::parse(address) else { return false };
    if u.scheme() != "https" {
        return false;
    }
    match u.host_str().unwrap_or_default() {
        "accounts.google.com" | "appleid.apple.com" | "login.microsoftonline.com" | "login.live.com" => true,
        "github.com" => u.path().starts_with("/login/oauth"),
        "www.facebook.com" | "m.facebook.com" | "web.facebook.com" => u.path().contains("/dialog/oauth"),
        _ => false,
    }
}
/// A page may also tell the browser how many things the add-ons blocked on it. Only a plain number is read.
const BLOCKED_PREFIX: &str = r#"{"cmd":"blocked","n":"#;

/// Any web page may send these three exact messages and nothing else: a click closes the menu, and Ctrl+Tab
/// (which a web view would otherwise swallow) switches tabs.
const DISMISS: &str = r#"{"cmd":"dismissMenu"}"#;
const NEXT_TAB: &str = r#"{"cmd":"nextTab"}"#;
const PREV_TAB: &str = r#"{"cmd":"prevTab"}"#;
const KEY_JS: &str = r#"window.addEventListener('keydown',function(e){if(e.ctrlKey&&!e.altKey&&!e.metaKey&&e.key==='Tab'){e.preventDefault();try{window.ipc.postMessage(e.shiftKey?'{"cmd":"prevTab"}':'{"cmd":"nextTab"}')}catch(x){}}},true);"#;
/// A page called window.close() (see PAGE_JS).
const PAGE_CLOSE: &str = r#"{"cmd":"pageClose"}"#;
/// The web view's own window.close() empties the tab and leaves it there, so the browser is told instead and closes
/// the tab properly (only a tab that a page opened).
const PAGE_JS: &str = r#"window.close=function(){try{window.ipc.postMessage('{"cmd":"pageClose"}')}catch(e){}};window.addEventListener('pointerdown',function(){try{window.ipc.postMessage('{"cmd":"dismissMenu"}')}catch(e){}},true);window.addEventListener('keydown',function(e){if(e.ctrlKey&&!e.altKey&&!e.metaKey&&e.key==='Tab'){e.preventDefault();try{window.ipc.postMessage(e.shiftKey?'{"cmd":"prevTab"}':'{"cmd":"nextTab"}')}catch(x){}}},true);"#;

/// Ctrl+T, Ctrl+W, Ctrl+Shift+T and Ctrl+1 to 9 (Command on a Mac), heard before the page can. The script keeps the
/// web view's own way of sending a message, as it was before any script of the page ran, so the page cannot read the
/// secret that goes with it, and only real key presses count.
const TAB_KEYS_JS: &str = r#"(function(){var w=window.chrome&&window.chrome.webview,h=window.webkit&&window.webkit.messageHandlers&&window.webkit.messageHandlers.ipc;var post=w?w.postMessage.bind(w):h?h.postMessage.bind(h):null;if(!post)return;var mac=RM_MAC;window.addEventListener('keydown',function(e){if(!e.isTrusted||e.altKey||!(mac?e.metaKey&&!e.ctrlKey:e.ctrlKey&&!e.metaKey))return;var k=String(e.key).toLowerCase(),c=String(e.code),a='';if(!/^[a-z]$/.test(k)&&/^Key[A-Z]$/.test(c))k=c.charAt(3).toLowerCase();var d=/^(Digit|Numpad)([1-9])$/.exec(c);if(d&&!e.shiftKey)a=d[2];else if(k==='t')a=e.shiftKey?'reopen':'new';else if(k==='w'&&!e.shiftKey)a='close';if(!a)return;e.preventDefault();if(!e.repeat)post('{"cmd":"tabKey","kt":"RM_KEY","do":"'+a+'"}')},true)})();"#;
const TAB_KEY_PREFIX: &str = r#"{"cmd":"tabKey","#;

/// Its own secret, not the one of the browser's pages: knowing it would allow these tab keys and nothing else.
fn key_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| format!("{:032x}", rand::random::<u128>()))
}

fn tab_keys_js() -> &'static str {
    static JS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    JS.get_or_init(|| {
        TAB_KEYS_JS
            .replace("RM_MAC", if cfg!(target_os = "macos") { "true" } else { "false" })
            .replace("RM_KEY", key_token())
    })
}

/// Closed tabs that can be opened again, at most.
const CLOSED_KEPT: usize = 25;
struct ClosedTab {
    url: String,
    at: usize,
    pinned: bool,
}
/// The menu of a tab (context.html).
const TABMENU_W: f64 = 250.0;
const TABMENU_H: f64 = 290.0;

const TAB_H: f64 = 40.0;
const BAR_H: f64 = 48.0;
const BM_H: f64 = 32.0;
/// Entries in the panel under the download button, at most.
const BUBBLE_DOWNLOADS: usize = 6;
/// A web view that never says the page has finished must not leave Stop and the spinner there for good.
const LOADING_LIMIT: Duration = Duration::from_secs(60);

/// The host of a web page as the site menu names it (no "www."), or None for the browser's own pages and the rest.
fn web_host(address: &str) -> Option<String> {
    let u = url::Url::parse(address).ok()?;
    if !matches!(u.scheme(), "http" | "https") || is_internal(address) {
        return None;
    }
    u.host_str().map(|h| h.strip_prefix("www.").unwrap_or(h).to_string())
}

/// What a page keeps apart from cookies. It can only be removed from inside the page.
const CLEAR_SITE_JS: &str = "(async()=>{try{localStorage.clear();sessionStorage.clear();\
if(indexedDB.databases)for(const d of await indexedDB.databases())indexedDB.deleteDatabase(d.name);\
if(window.caches)for(const k of await caches.keys())await caches.delete(k);\
if(navigator.serviceWorker)for(const r of await navigator.serviceWorker.getRegistrations())await r.unregister()\
}catch(e){}location.reload()})()";

/// Puts a short key in place of each tab's logo and gives back the logos that are sent for the first time.
fn new_icons(tabs: &mut Value, sent: &mut std::collections::HashSet<String>) -> serde_json::Map<String, Value> {
    use std::hash::{Hash, Hasher};
    let mut new = serde_json::Map::new();
    for t in tabs.as_array_mut().into_iter().flatten() {
        let Some(icon) = t["icon"].as_str().filter(|i| !i.is_empty()) else { continue };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        icon.hash(&mut h);
        let key = format!("#{:x}", h.finish());
        if sent.insert(key.clone()) {
            new.insert(key.clone(), json!(icon));
        }
        t["icon"] = json!(key);
    }
    new
}

fn is_loading(since: Option<Instant>) -> bool {
    since.map(|t| t.elapsed() < LOADING_LIMIT).unwrap_or(false)
}
const MENU_W: f64 = 300.0;
const NOTE_W: f64 = 330.0;
const SITE_W: f64 = 320.0;
/// The site menu until it says how tall it is.
const SITE_H: f64 = 204.0;
const NOTE_H: f64 = 162.0;
const MENU_H: f64 = 726.0;
/// The Ask Claude panel: its width, and the height of its row of buttons.
const ASK_W: f64 = 400.0;
const ASK_HEAD: f64 = 150.0;
/// The menu for selected text.
const CTX_W: f64 = 320.0;
const CTX_H: f64 = 328.0;
/// The menu for the page itself (same width).
const CTX_PAGE_H: f64 = 368.0;
/// The card under a tab (ui/card.html): its width, the height of its two lines and the most the picture may take.
const CARD_W: f64 = 280.0;
const CARD_HEAD: f64 = 54.0;
const CARD_SHOT: f64 = 180.0;
const TABS_W: f64 = 380.0;
const TABS_H: f64 = 440.0;
/// Width of the tab list when tabs are on the side. Must match --sidew in ui/chrome.html.
const SIDE_W: f64 = 232.0;
/// Without a title bar the window has no border to grab, so a thin frame of toolbar colour is left round the
/// pages and the toolbar view draws the resize handles in it. Must match --edge in ui/chrome.html.
const EDGE: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum MenuKind {
    TabMenu,
    Main,
    /// "Scan QR code": the address of the page as a picture.
    Qr,
    Tabs,
    /// The list of saved logins or addresses under a field of a page.
    Fill,
    /// "Save password?" at the top right.
    SavePw,
    /// "Translate this page?" at the top right.
    Translate,
    /// The list of suggestions under the address bar while something is typed in it.
    Omni,
    /// The recent downloads, under the toolbar's download button.
    Downloads,
    /// The add-ons with their switches, under the puzzle button.
    Addons,
    /// The menu of the site in front, under the button before its address.
    Site,
    /// What can be done with selected text, where it was right-clicked.
    Context,
}

/// A login the person typed on a page, waiting for the answer to "save this password?".
struct PendingPw {
    tab: u32,
    origin: String,
    user: String,
    pass: String,
    /// The same site and user name are saved with another password.
    update: bool,
    at: Instant,
    shown: bool,
}

/// The tab the open translate box (the one under the address bar's translate button) is about.
struct PendingTr {
    tab: u32,
}

/// What the open list of suggestions is for.
struct FillCtx {
    tab: u32,
    origin: String,
    addr: bool,
}

/// Height of the bookmarks bar: 0 when it is hidden. "newtab" shows it only on the new tab page.
fn bm_height(s: &Settings, on_newtab: bool) -> f64 {
    match s.bookmarks_bar.as_str() {
        "never" => 0.0,
        "newtab" if !on_newtab => 0.0,
        _ => BM_H,
    }
}

/// Height of everything above the page: tab strip (unless the tabs are on the side), address bar, bookmarks bar.
fn top_height(s: &Settings, on_newtab: bool) -> f64 {
    (if s.vertical_tabs { 0.0 } else { TAB_H }) + BAR_H + bm_height(s, on_newtab)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Chrome,
    Menu,
    Page(u32),
}

/// The buttons (a page of the browser) and under them claude.ai (an ordinary web page with no way to reach the browser).
struct AskPanel {
    head: WebView,
    chat: WebView,
    open: bool,
}

/// Results coming back from worker threads that talk to OneDrive.
pub enum CloudMsg {
    SignedIn {
        page: u32,
        provider: Provider,
        account: String,
    },
    BackedUp {
        page: u32,
    },
    Backups {
        page: u32,
        list: Vec<cloud::BackupMeta>,
    },
    Restored {
        page: u32,
        payload: Payload,
    },
    Deleted {
        page: u32,
    },
    Failed {
        page: u32,
        error: String,
    },
    /// Signing in failed or was cancelled (the sign-in tab is closed and the page that asked is told).
    SignInFailed {
        page: u32,
        error: String,
    },
    /// The folder window of "Change" (Downloads settings) was closed: the folder, nothing (cancelled) or why it failed.
    DownloadDir {
        page: u32,
        result: Result<Option<PathBuf>, String>,
    },
    /// What the system said about the default browser, and what "Make default" did (a line for the person).
    DefaultBrowser {
        page: u32,
        status: defaultbrowser::Status,
        msg: Option<String>,
    },
    /// Google Translate answered for a batch of text of a page (tab, which translation, which batch).
    Translated {
        tab: u32,
        run: u32,
        id: u32,
        out: Vec<String>,
    },
    /// Google Translate could not be asked, or its answer could not be used.
    TranslateFailed {
        tab: u32,
        run: u32,
        error: String,
    },
}

/// What the download handler of every tab needs to know. It runs inside a web view callback, so it reads a copy.
struct DlPrefs {
    dir: String,
    ask: bool,
}

/// Asks Google Translate for an address made by translate::request_url. The error is a sentence for the person.
/// (The free address the translate button of the Google Translate page itself uses; it has no key and no promise.)
fn google_get(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (compatible; RMBrowser)")
        .build();
    match agent.get(url).call() {
        Ok(r) => r.into_string().map_err(|_| "Google Translate sent an answer that could not be read.".to_string()),
        Err(ureq::Error::Status(429, _)) | Err(ureq::Error::Status(503, _)) => {
            Err("Google is limiting translation for now. Try again in a little while.".to_string())
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("Google Translate said no (error {code}).")),
        Err(_) => Err("Could not reach Google Translate. Check the connection.".to_string()),
    }
}

/// Asks a search engine for suggestions. Only the addresses suggest::allowed lets through, no redirects, no cookies, a few
/// seconds at most and at most 64 KB of answer. Any failure is an error, which the list shows as "no suggestions".
fn suggest_get(url: &str) -> Result<String, String> {
    use std::io::Read;
    const MAX_BYTES: u64 = 64 * 1024;
    if !suggest::allowed(url) {
        return Err("not a suggestion address".to_string());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(Duration::from_secs(3))
        .redirects(0)
        .user_agent("Mozilla/5.0 (compatible; RMBrowser)")
        .build();
    let r = agent.get(url).set("Accept", "application/json,*/*").call().map_err(|_| "no answer".to_string())?;
    if r.status() != 200 {
        return Err("no suggestions".to_string());
    }
    let mut body = Vec::new();
    r.into_reader().take(MAX_BYTES + 1).read_to_end(&mut body).map_err(|_| "unreadable answer".to_string())?;
    if body.len() as u64 > MAX_BYTES {
        return Err("too much".to_string());
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// The folder downloads go to: the chosen one if it can be used, otherwise the system Downloads folder.
fn download_folder(custom: &str) -> PathBuf {
    if !custom.is_empty() {
        let p = PathBuf::from(custom);
        if p.is_dir() || std::fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))).unwrap_or_else(|| PathBuf::from("."))
}

/// Opens the system's notification settings. False when there is no such page to open.
fn open_notification_settings() -> bool {
    if cfg!(target_os = "windows") {
        return open::that_detached("ms-settings:notifications").is_ok();
    }
    if cfg!(target_os = "linux") {
        // GNOME, then KDE.
        let tries: [(&str, &[&str]); 3] = [
            ("gnome-control-center", &["notifications"]),
            ("systemsettings", &["kcm_notifications"]),
            ("systemsettings5", &["kcm_notifications"]),
        ];
        return tries.iter().any(|(program, args)| std::process::Command::new(program).args(*args).spawn().is_ok());
    }
    false
}

/// The file name in the address of a download (used when the web view does not suggest one).
fn url_file_name(u: &str) -> String {
    u.split(['?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or("download")
        .to_string()
}

// ---------------------------------------------------------------- platform glue
// Windows, macOS and Android can host child web views directly.
// On Linux every web view is placed inside one GTK Fixed container.

#[cfg(target_os = "linux")]
type Surface = gtk::Fixed;
#[cfg(not(target_os = "linux"))]
type Surface = ();

#[cfg(target_os = "linux")]
fn make_surface(window: &Window) -> Surface {
    use gtk::prelude::*;
    use tao::platform::unix::WindowExtUnix;
    let vbox = window.default_vbox().expect("the window has no default vbox");
    let fixed = gtk::Fixed::new();
    vbox.pack_start(&fixed, true, true, 0);
    fixed.show_all();
    fixed
}
#[cfg(not(target_os = "linux"))]
fn make_surface(_window: &Window) -> Surface {}

#[cfg(target_os = "linux")]
fn attach(builder: WebViewBuilder, _window: &Window, surface: &Surface) -> WebView {
    use wry::WebViewBuilderExtUnix;
    builder.build_gtk(surface).expect("could not create a web view")
}
#[cfg(not(target_os = "linux"))]
fn attach(builder: WebViewBuilder, window: &Window, _surface: &Surface) -> WebView {
    builder.build_as_child(window).expect("could not create a web view")
}

/// The start-up options for the preferred languages, decided once when the program starts (None: the default list).
static LANG_ARGS: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// WebView2 sends the languages it is started with to websites (Accept-Language). Only Windows has this: the other
/// systems send the languages of the operating system.
#[cfg(target_os = "windows")]
fn with_lang_args(builder: WebViewBuilder) -> WebViewBuilder {
    use wry::WebViewBuilderExtWindows;
    match LANG_ARGS.get().cloned().flatten() {
        Some(args) => builder.with_additional_browser_args(args),
        None => builder,
    }
}
#[cfg(not(target_os = "windows"))]
fn with_lang_args(builder: WebViewBuilder) -> WebViewBuilder {
    builder
}

// ---------------------------------------------------------------- helpers

/// Web views reach the browser's own pages at app://localhost (http://app.localhost on Windows).
fn origin() -> &'static str {
    if cfg!(any(windows, target_os = "android")) {
        "http://app.localhost"
    } else {
        "app://localhost"
    }
}

/// The PDF editor has an address of its own: it reads files that came from anywhere, and being a different origin it
/// can reach neither the other pages of the browser nor the secret that lets them give commands.
fn pdf_origin() -> &'static str {
    if cfg!(any(windows, target_os = "android")) {
        "http://rmpdf.localhost"
    } else {
        "rmpdf://localhost"
    }
}

fn internal(page: &str) -> String {
    if page == "pdf" {
        return format!("{}/pdf", pdf_origin());
    }
    format!("{}/{}", origin(), page)
}

/// True for the browser's own pages. The address must be exactly the origin or below it: a web address that only
/// begins like it (http://app.localhost.example.com/ on Windows) is a web page, and web pages may not give commands.
fn is_internal(url: &str) -> bool {
    crate::textutil::is_on_origin(url, origin()) || crate::textutil::is_on_origin(url, pdf_origin())
}

/// What the address bar shows: about:settings instead of the real app:// address.
fn display(url: &str) -> String {
    // a PDF file of this computer shows where it is
    if crate::textutil::is_on_origin(url, pdf_origin()) {
        if let Some(path) = pdffile::token_of(url).and_then(|t| pdffile::path_of(&t)) {
            return path.display().to_string();
        }
    }
    match url.strip_prefix(origin()).or_else(|| url.strip_prefix(pdf_origin())) {
        Some(p) if is_internal(url) => format!("about:{}", p.trim_start_matches('/')),
        _ => url.to_string(),
    }
}

/// A secret of this run that only the browser's own pages are given: their commands must carry it. The address of the
/// sender is not enough on every system (it can already be an own page while the web page that asked for it still runs).
fn page_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| format!("{:032x}", rand::random::<u128>()))
}

/// Runs `call` only while the document is at `origin`. What is put into a page (saved logins, addresses, what the
/// browser's own pages show) must not reach the page that has taken its place in the meantime: a web page cannot fake
/// `location`, unlike the functions it could define under our names.
fn only_at(origin: &str, call: &str) -> String {
    format!("if(location.protocol+'//'+location.host==={}){{{call}}}", json!(origin))
}

fn serve(req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let (kind, body): (&str, &'static [u8]) = match req.uri().path() {
        "/chrome" => ("text/html; charset=utf-8", CHROME_HTML.as_bytes()),
        "/menu" => ("text/html; charset=utf-8", MENU_HTML.as_bytes()),
        "/source" => ("text/html; charset=utf-8", SOURCE_HTML.as_bytes()),
        "/qr" => ("text/html; charset=utf-8", QR_HTML.as_bytes()),
        "/card" => ("text/html; charset=utf-8", CARD_HTML.as_bytes()),
        "/ask" => ("text/html; charset=utf-8", ASK_HTML.as_bytes()),
        "/context" => ("text/html; charset=utf-8", CONTEXT_HTML.as_bytes()),
        "/tabsearch" => ("text/html; charset=utf-8", TABSEARCH_HTML.as_bytes()),
        "/bubble" => ("text/html; charset=utf-8", BUBBLE_HTML.as_bytes()),
        "/pwpopup" => ("text/html; charset=utf-8", PWPOPUP_HTML.as_bytes()),
        "/omnibox" => ("text/html; charset=utf-8", OMNIBOX_HTML.as_bytes()),
        "/logo.png" => ("image/png", LOGO_PNG),
        "/licenses.js" => ("text/javascript; charset=utf-8", LICENSES_JS.as_bytes()),
        // newtab, settings, history, bookmarks, downloads, help, welcome
        _ => {
            // no web page can read these pages or put them in a frame, so the secret in them stays theirs
            let html = PAGES_HTML
                .replace("__RM_PAGE_TOKEN__", page_token())
                .replace("/*__RM_I18N__*/ null", &format!("({I18N_JS}\n)"));
            return Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .header("X-Frame-Options", "DENY")
                .header("Cross-Origin-Resource-Policy", "same-origin")
                .body(Cow::Owned(html.into_bytes()))
                .unwrap();
        }
    };
    // the toolbar, menus and boxes get the translations after their own script
    let body = if kind.starts_with("text/html") {
        let lang = UI_LANG.lock().map(|l| l.clone()).unwrap_or_default();
        let mut html = body.to_vec();
        html.extend_from_slice(translate_view(&lang).as_bytes());
        Cow::Owned(html)
    } else {
        Cow::Borrowed(body)
    };
    Response::builder().header("Content-Type", kind).body(body).unwrap()
}

/// The files of the PDF editor (ui/pdf), with the policy on every one of them: the worker that takes a PDF apart has
/// the policy its own file came with.
/// The editor's address for a PDF file of this computer.
fn pdf_address(path: &std::path::Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let name: String = url::form_urlencoded::byte_serialize(name.as_bytes()).collect();
    format!("{}?file={}&name={name}", internal("pdf"), pdffile::add(path))
}

fn serve_pdf(req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    const HTML: &str = "text/html; charset=utf-8";
    const JS: &str = "text/javascript; charset=utf-8";
    let file = |kind: &'static str, body: &'static str| Some((kind, Cow::Borrowed(body.as_bytes())));
    let found = match req.uri().path() {
        "/pdf" => file(HTML, include_str!("../ui/pdf/editor.html")),
        // the file the person opened, asked for by its token
        "/pdf/file" => req
            .uri()
            .query()
            .and_then(|q| q.strip_prefix("t="))
            .and_then(pdffile::read)
            .map(|bytes| ("application/pdf", Cow::Owned(bytes))),
        "/pdf/editor.mjs" => file(JS, include_str!("../ui/pdf/editor.mjs")),
        "/pdf/lines.mjs" => file(JS, include_str!("../ui/pdf/lines.mjs")),
        "/pdf/strip.mjs" => file(JS, include_str!("../ui/pdf/strip.mjs")),
        "/pdf/text.mjs" => file(JS, include_str!("../ui/pdf/text.mjs")),
        "/pdf/pictures.mjs" => file(JS, include_str!("../ui/pdf/pictures.mjs")),
        "/pdf/pdf.min.mjs" => file(JS, include_str!("../ui/pdf/pdf.min.mjs")),
        "/pdf/pdf.worker.min.mjs" => file(JS, include_str!("../ui/pdf/pdf.worker.min.mjs")),
        "/pdf/pdf-lib.min.js" => file(JS, include_str!("../ui/pdf/pdf-lib.min.js")),
        // scanned pages use these two kinds of picture
        "/pdf/jbig2_nowasm_fallback.js" => file(JS, include_str!("../ui/pdf/jbig2_nowasm_fallback.js")),
        "/pdf/openjpeg_nowasm_fallback.js" => file(JS, include_str!("../ui/pdf/openjpeg_nowasm_fallback.js")),
        "/pdf/i18n.js" => {
            let lang = UI_LANG.lock().map(|l| l.clone()).unwrap_or_default();
            let theme = UI_THEME.lock().map(|t| t.to_lowercase()).unwrap_or_default();
            let script = format!(
                "(()=>{{const i=({I18N_JS}\n)();const again=i.watch(document.documentElement);if(i.use({}))again();\
                 const t={};if(t==='light'||t==='dark')document.documentElement.dataset.theme=t}})()",
                json!(lang),
                json!(theme)
            );
            Some((JS, Cow::Owned(script.into_bytes())))
        }
        _ => None,
    };
    let status = if found.is_some() { 200 } else { 404 };
    let (kind, body) = found.unwrap_or(("text/plain", Cow::Borrowed(&b""[..])));
    Response::builder()
        .status(status)
        .header("Content-Type", kind)
        .header("Content-Security-Policy", PDF_POLICY)
        .header("X-Content-Type-Options", "nosniff")
        .header("X-Frame-Options", "DENY")
        .body(body)
        .unwrap()
}

/// The script that keeps one of the browser's views in the chosen language. `__rmLang` changes it later.
fn translate_view(lang: &str) -> String {
    format!(
        "<script>(()=>{{const i=({I18N_JS}\n)();const again=i.watch(document.documentElement);\
         window.__rmLang=l=>{{if(i.use(l))again()}};window.__rmLang({})}})()</script>",
        json!(lang)
    )
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w.max(1.0), h.max(1.0)).into() }
}

/// How tall one line of the list under the address bar is, and what is added for its border and padding.
/// Must match ui/omnibox.html.
const OMNI_ROW: f64 = 36.0;
const OMNI_PAD: f64 = 10.0;

/// The list under the address bar: what was typed, the lines for it, and which one is picked with the arrow keys.
#[derive(Default)]
struct Omni {
    /// What the person typed (not what an arrow key put in the box).
    typed: String,
    /// The typed text with the completion added, when there is one.
    inline: Option<String>,
    /// Whether the last change was typing at the end of the text, which is when a completion is added.
    inline_ok: bool,
    rows: Vec<suggest::Row>,
    /// The picked line, if any. A typed text starts on its first line (the one Enter opens); an empty box on none.
    sel: Option<usize>,
    /// What the search engine suggested (kept while newer suggestions are on the way).
    net: Vec<String>,
    /// Left side, bottom and width of the address field in the toolbar view, which starts at the corner of the window.
    at: (f64, f64, f64),
    /// Goes up with every change of the text and when the list closes: an answer of the engine is used only when it
    /// carries the latest number.
    seq: Arc<AtomicU64>,
}

/// "site wants to show notifications", waiting for Allow or Block in a small view of its own.
struct NoteAsk {
    view: WebView,
    question: u64,
    /// The tab that asked (None: the Ask Claude panel) and the site it was on then.
    tab: Option<u32>,
    page: Option<String>,
    /// Who wants to show notifications.
    site: String,
}

struct Tab {
    pinned: bool,
    /// The last web address this tab was at: what is kept of a pinned tab (a page that fails to load shows as blank).
    web: String,
    id: u32,
    view: WebView,
    url: String,
    title: String,
    private: bool,
    zoom: f64,
    /// Which version of the add-on settings this tab's web view was made with (see Browser::addons_gen).
    baked: u32,
    /// What the add-ons blocked on the current page, as the page last reported it.
    blocked: u32,
    /// The language of the page and whether it is translated (see translate::TabTr).
    tr: translate::TabTr,
    /// Since when a page has been on its way: the toolbar shows Stop and the tab a spinner (see is_loading).
    loading: Option<Instant>,
    /// The tab whose page opened this one (a target=_blank link or window.open).
    opener: Option<u32>,
    /// The site's logo (a data: address), the site it belongs to and what the page asked for.
    icon: String,
    icon_site: String,
    icon_asked: String,
    /// A picture of the page for the card under the tab (a data: address), and the site it was taken on.
    thumb: String,
    thumb_site: String,
    /// This tab has had a page to show. A tab a page opened only to hand over a file never has.
    shown: bool,
    /// Downloads of this tab that are still running.
    downloads: u32,
}

// Fields drop in this order: web views first, then the window they live in.
pub struct Browser {
    tabs: Vec<Tab>,
    /// Tabs taken out of the tab row whose web view has to stay a while (see park_tab), and since when.
    parked: Vec<(Tab, Instant)>,
    chrome: WebView,
    /// The Ask Claude panel beside the page: made when first opened, then only hidden, so the chat stays.
    ask: Option<AskPanel>,
    /// What the panel last said, for when its page has only just loaded.
    ask_note: String,
    /// Where the last right-click on selected text was, in the window, and what was selected (the page's answer).
    sel_at: (f64, f64),
    sel_asked: Option<Instant>,
    picked: Option<String>,
    /// The right-click menu that is open (or opening) is the one for the page, not for selected text.
    page_menu: bool,
    /// The tab whose menu is open.
    tab_menu: u32,
    closed: Vec<ClosedTab>,
    /// Logos the toolbar already has (by their key), so that each is sent once and not with every change.
    sent_icons: std::cell::RefCell<std::collections::HashSet<String>>,
    /// The tab and address whose source was asked for.
    source_asked: Option<(u32, String)>,
    /// The sources being shown: by the tab they are shown in, the address and the text.
    sources: std::collections::HashMap<u32, (String, String)>,
    /// The address in the QR box, and its picture.
    qr: Option<(String, Vec<u8>)>,
    /// The card under the tab the pointer rests on, and which tab it shows.
    card: Option<(u32, WebView)>,
    /// When a picture of the page was last taken.
    snapped: Option<Instant>,
    /// Logos fetched in this run, by what the page asked for.
    icons: std::collections::HashMap<String, String>,
    /// Only exists while the menu (or the tab search list) is open (see open_popup).
    menu: Option<WebView>,
    note: Option<NoteAsk>,
    /// The site menu: where its button is, how tall it is, and the tab and site it was opened for.
    site_x: f64,
    site_h: f64,
    site_for: (u32, String),
    menu_kind: MenuKind,
    /// Downloads started since the browser was opened: the toolbar's button shows once there is one.
    dl_seq: u32,
    /// A download ended and its list has not been looked at yet.
    dl_unseen: bool,
    /// An add-on switch was changed in the open panel: the page is made again when the panel has closed.
    addons_dirty: bool,
    omni: Omni,
    /// What the toolbar was last told: is the ⋮ menu open (it shows the logo then).
    menu_shown: bool,
    /// Tabs, most recently used first.
    recent: Vec<u32>,
    window: Window,
    surface: Surface,
    proxy: EventLoopProxy<UserEvent>,
    state: State,
    active: u32,
    next_id: u32,
    menu_closed: Option<(Instant, MenuKind)>,
    update: Status,
    found: Option<update::Found>,
    ready: Option<PathBuf>,
    busy: bool,
    last_checked: Option<Instant>,
    last_active: Instant,
    focused: bool,
    quit: bool,
    was_max: bool,
    /// Goes up whenever an add-on setting changes. A tab made with an older number is made again before it is used.
    addons_gen: u32,
    /// When a video download was last asked for: one a second is enough.
    video_asked: Option<Instant>,
    /// While a tab a page asked for is being made: the address of that page.
    popup_from: Option<String>,
    /// The Site settings, as the tabs' permission callbacks see them (see sync_dl_prefs).
    site_rules: permissions::SharedRules,
    /// Download folder and "ask where to save", as the tabs' download handlers see them (see sync_dl_prefs).
    dl_prefs: Arc<Mutex<DlPrefs>>,
    /// The tab showing the sign-in page of the backup account, while a sign-in is going on.
    signin_tab: Option<u32>,
    /// The saved passwords and addresses. Opened the first time they are needed (see vault()).
    vault: Option<vault::Vault>,
    /// A downloaded backup that waits for its backup password, and the page that asked for it.
    pending_restore: Option<(u32, Payload)>,
    /// Why the vault could not be opened, shown in the settings. Kept until "Try again".
    vault_err: Option<String>,
    pending_pw: Option<PendingPw>,
    pending_tr: Option<PendingTr>,
    /// The web view start-up options for the languages this run was started with (see translate::browser_args).
    lang_boot: Option<String>,
    fill_ctx: Option<FillCtx>,
    /// Where the list of suggestions sits in the window: x, y, width, height.
    fill_box: (f64, f64, f64, f64),
    /// Is RM Browser the default browser? None until the system was asked.
    default_status: Option<defaultbrowser::Status>,
    default_msg: Option<String>,
    default_checking: bool,
}

impl Browser {
    pub fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> Self {
        let (mut state, first_run) = State::load();
        // Google Drive backup was removed: a computer that was connected to it is simply not connected any more.
        if matches!(state.backup.provider.as_deref(), Some(p) if Provider::parse(p).is_none()) {
            oauth::forget_google();
            state.backup.provider = None;
            state.backup.account = None;
            state.save();
        }
        // Nothing can still be downloading when the browser starts: those downloads were cut off.
        let mut cut_off = false;
        for d in state.downloads.iter_mut() {
            // the numbers for Pause and Resume belong to one run of the browser
            d.op = 0;
            d.paused = false;
        }
        for d in state.downloads.iter_mut().filter(|d| d.status == "downloading") {
            d.status = "failed".into();
            cut_off = true;
        }
        if cut_off {
            state.save();
        }
        let surface = make_surface(&window);
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        // Every tab and layout() sets the real size right after the first tab exists.
        let ch = top_height(&state.settings, true);
        // Every web view is made with the same start-up options, so they are decided once, before the first one.
        let lang_boot = translate::browser_args(&state.settings.languages);
        let _ = LANG_ARGS.set(lang_boot.clone());
        let p = proxy.clone();
        let chrome = attach(
            with_lang_args(WebViewBuilder::new())
                .with_bounds(rect(0.0, 0.0, size.width, ch))
                .with_url(internal("chrome"))
                .with_custom_protocol("app".into(), |_, req| serve(&req))
                .with_initialization_script(KEY_JS)
                .with_initialization_script(tab_keys_js())
                .with_ipc_handler(move |req: Request<String>| {
                    if is_internal(&req.uri().to_string()) {
                        let _ = p.send_event(UserEvent::Ipc { from: Source::Chrome, msg: req.into_body() });
                    }
                }),
            &window,
            &surface,
        );

        // Once a minute: look for updates, and finish one while the user is away.
        let p = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            while p.send_event(UserEvent::Tick).is_ok() {
                std::thread::sleep(Duration::from_secs(60));
            }
        });

        let mut b = Browser {
            tabs: vec![],
            parked: Vec::new(),
            chrome,
            ask: None,
            ask_note: String::new(),
            sel_at: (0.0, 0.0),
            sel_asked: None,
            picked: None,
            page_menu: false,
            tab_menu: 0,
            closed: Vec::new(),
            sent_icons: Default::default(),
            source_asked: None,
            sources: Default::default(),
            qr: None,
            icons: Default::default(),
            card: None,
            snapped: None,
            menu: None,
            menu_kind: MenuKind::Main,
            dl_seq: 0,
            dl_unseen: false,
            addons_dirty: false,
            omni: Omni::default(),
            menu_shown: false,
            recent: vec![],
            window,
            surface,
            proxy,
            state,
            active: 0,
            next_id: 1,
            menu_closed: None,
            update: if update::repo().is_some() { Status::Idle } else { Status::Off },
            found: None,
            ready: None,
            busy: false,
            last_checked: None,
            last_active: Instant::now(),
            focused: true,
            quit: false,
            was_max: false,
            addons_gen: 0,
            video_asked: None,
            popup_from: None,
            dl_prefs: Arc::new(Mutex::new(DlPrefs { dir: String::new(), ask: false })),
            site_rules: Default::default(),
            signin_tab: None,
            vault: None,
            pending_restore: None,
            vault_err: None,
            pending_pw: None,
            pending_tr: None,
            lang_boot,
            fill_ctx: None,
            fill_box: (0.0, 0.0, 300.0, 120.0),
            default_status: None,
            note: None,
            site_x: 0.0,
            site_h: SITE_H,
            site_for: (0, String::new()),
            default_msg: None,
            default_checking: false,
        };
        b.sync_dl_prefs();
        // After a restart that finished an update, the tabs come back.
        let saved = std::mem::take(&mut b.state.restore_tabs);
        let pins = b.state.pinned_tabs.clone();
        if saved.is_empty() {
            for u in pins.iter().take(30) {
                let id = b.new_tab_with(u.clone(), false);
                b.mark_pinned(id);
            }
            // A first launch opens the "Restore your data?" page instead of the new tab page.
            b.new_tab_with(internal(if first_run { "welcome" } else { "newtab" }), false);
        } else {
            for (i, u) in saved.into_iter().take(30).enumerate() {
                // the pinned tabs are the first ones of the row
                let pinned = pins.get(i) == Some(&u);
                let id = b.new_tab_with(u, false);
                if pinned {
                    b.mark_pinned(id);
                }
            }
            b.state.save();
            if let Some(id) = b.tabs.first().map(|t| t.id) {
                b.select(id);
            }
        }
        // A link opened with RM Browser from another app (Windows "Select an app", Linux, "Open with") comes as an
        // argument. It opens in front.
        if let Some(path) = launch::pdf_from_args(std::env::args().skip(1)) {
            b.open_pdf(&path);
        } else if let Some(u) = launch::from_args(std::env::args().skip(1)) {
            b.new_tab_with(u, false);
        }
        // Settings leaves "Default browser" out while RM Browser is the default: known before it is first opened
        b.start_default_check(0, false);
        // DevTools opens beside the browser
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowExtWindows;
            crate::devside::watch(&b.chrome, b.window.hwnd());
        }
        b
    }

    pub fn shutdown(&mut self) {
        self.state.save();
        State::flush();
    }

    // ------------------------------------------------------------ layout

    fn size(&self) -> (f64, f64) {
        let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        (s.width, s.height)
    }

    fn on_newtab(&self) -> bool {
        self.active_tab().map(|t| t.url.starts_with(&internal("newtab"))).unwrap_or(true)
    }

    /// True when the system title bar is hidden (Windows, unless Settings, Appearance keeps it).
    fn frameless(&self) -> bool {
        cfg!(target_os = "windows") && !self.state.settings.system_titlebar
    }

    /// Width of the frame left round the pages: only without a title bar, and not when the window is maximized.
    fn edge(&self) -> f64 {
        if self.frameless() && !self.window.is_maximized() {
            EDGE
        } else {
            0.0
        }
    }

    /// Where the page of a tab goes: x, y, width, height.
    fn content_rect(&self) -> (f64, f64, f64, f64) {
        let (w, h) = self.size();
        let e = self.edge();
        let top = top_height(&self.state.settings, self.on_newtab());
        let x = if self.state.settings.vertical_tabs { SIDE_W.min(w * 0.6) } else { e };
        (x, top, (w - x - e - self.ask_width()).max(1.0), (h - top - e).max(1.0))
    }

    /// How much of the width the Ask Claude panel takes: none when it is closed, never more than half.
    fn ask_width(&self) -> f64 {
        if !self.ask.as_ref().is_some_and(|a| a.open) {
            return 0.0;
        }
        let (w, _) = self.size();
        ASK_W.min(w * 0.5)
    }

    /// The window changed size, or was maximized or restored.
    pub fn on_resized(&mut self) {
        self.card = None;
        self.layout();
        let m = self.window.is_maximized();
        if m != self.was_max {
            self.was_max = m;
            self.push_chrome();
        }
    }

    /// Makes the window's title bar match the setting.
    fn apply_frame(&self) {
        let want = !self.frameless();
        if self.window.is_decorated() != want {
            self.window.set_decorations(want);
        }
    }

    pub fn layout(&self) {
        let (w, h) = self.size();
        let (x, y, cw, ch) = self.content_rect();
        // With tabs on the side, or no title bar, the toolbar view spans the whole window and the pages sit on top
        // of it (so the frame round the pages is the toolbar view showing through).
        let full = self.state.settings.vertical_tabs || self.frameless();
        let chrome = if full { rect(0.0, 0.0, w, h) } else { rect(0.0, 0.0, w, y) };
        let _ = self.chrome.set_bounds(chrome);
        for t in &self.tabs {
            let _ = t.view.set_bounds(rect(x, y, cw, ch));
            let _ = t.view.set_visible(t.id == self.active);
            // The tabs behind are asked to use less memory. Their scripts and connections go on (notifications too).
            #[cfg(windows)]
            {
                use wry::{MemoryUsageLevel, WebViewExtWindows};
                let level = if t.id == self.active { MemoryUsageLevel::Normal } else { MemoryUsageLevel::Low };
                let _ = t.view.set_memory_usage_level(level);
            }
        }
        if let Some(a) = &self.ask {
            let aw = self.ask_width();
            if a.open {
                let head = ASK_HEAD.min(ch);
                let _ = a.head.set_bounds(rect(x + cw, y, aw, head));
                let _ = a.chat.set_bounds(rect(x + cw, y + head, aw, (ch - head).max(1.0)));
            }
            let _ = a.head.set_visible(a.open);
            let _ = a.chat.set_visible(a.open);
        }
        if let Some(n) = &self.note {
            let _ = n.view.set_bounds(self.note_rect(&n.site));
            // it belongs to its tab, and is there again when the person comes back to it
            let _ = n.view.set_visible(n.tab.map_or(true, |t| t == self.active));
        }
        if let Some(m) = &self.menu {
            let _ = m.set_bounds(self.menu_rect());
        }
    }

    /// Where "site wants to show notifications" goes: under the start of the address bar, as in Chrome.
    fn note_rect(&self, site: &str) -> Rect {
        let (w, h) = self.size();
        let vertical = self.state.settings.vertical_tabs;
        let top = if vertical { BAR_H } else { TAB_H + BAR_H };
        let side = if vertical { SIDE_W.min(w * 0.6) } else { 0.0 };
        let mw = NOTE_W.min(w - 16.0);
        // a long name of a site takes more lines: it is never cut short, since its end says whose it is
        let more = (site.chars().count() / 24).min(6) as f64;
        rect((side + 112.0).min(w - mw - 8.0).max(8.0), top - 4.0, mw, (NOTE_H + more * 22.0).min(h - top - 8.0))
    }

    fn show_note(&mut self, question: u64, tab: Option<u32>, site: String) {
        let page = match tab {
            Some(id) => match self.tabs.iter().find(|t| t.id == id) {
                Some(t) => sites::site_of(&t.url),
                None => {
                    permissions::answer(question, None);
                    return;
                }
            },
            None => None,
        };
        self.card = None;
        let url = format!("{}#theme={}", internal("bubble"), self.state.settings.theme);
        let init = format!("window.__B={};", json!({ "kind": "notify", "site": site }));
        let p = self.proxy.clone();
        let builder = with_lang_args(WebViewBuilder::new())
            .with_bounds(self.note_rect(&site))
            .with_url(url)
            .with_initialization_script(init.as_str())
            .with_custom_protocol("app".into(), |_, req| serve(&req))
            .with_ipc_handler(move |req: Request<String>| {
                if is_internal(&req.uri().to_string()) {
                    let _ = p.send_event(UserEvent::Ipc { from: Source::Menu, msg: req.into_body() });
                }
            });
        let view = attach(builder, &self.window, &self.surface);
        let _ = view.set_visible(tab.map_or(true, |t| t == self.active));
        self.note = Some(NoteAsk { view, question, tab, page, site });
    }

    /// Allow (true), Block (false), or closed without choosing (None).
    fn answer_note(&mut self, allow: Option<bool>) {
        let Some(note) = self.note.take() else { return };
        if let Some((site, allow)) = permissions::answer(note.question, allow) {
            sites::set_choice(&mut self.state.settings, &site, sites::NOTIFICATIONS, if allow { 1 } else { 2 });
            self.state.save();
            // the views read the Site settings from a copy, which saving refreshes
            self.push_all_pages();
        }
    }

    /// Opens or closes the Ask Claude panel.
    fn toggle_ask(&mut self) {
        match &mut self.ask {
            Some(a) => a.open = !a.open,
            None => {
                // where layout() will put them: a view has to be given a place when it is made
                let (x, y, cw, ch) = self.content_rect();
                let (w, _) = self.size();
                let aw = ASK_W.min(w * 0.5);
                let left = x + cw - aw;
                let head = ASK_HEAD.min(ch);
                self.ask = Some(self.build_ask(rect(left, y, aw, head), rect(left, y + head, aw, ch - head)));
            }
        }
        self.layout();
        // back to the page when it closes
        if !self.ask.as_ref().is_some_and(|a| a.open) {
            if let Some(t) = self.active_tab() {
                let _ = t.view.focus();
            }
        }
    }

    fn build_ask(&self, top: Rect, rest: Rect) -> AskPanel {
        let p = self.proxy.clone();
        let url = format!("{}#theme={}", internal("ask"), self.state.settings.theme);
        let head = attach(
            with_lang_args(WebViewBuilder::new())
                .with_bounds(top)
                .with_url(url)
                .with_custom_protocol("app".into(), |_, req| serve(&req))
                .with_initialization_script(KEY_JS)
                .with_initialization_script(tab_keys_js())
                .with_ipc_handler(move |req: Request<String>| {
                    if is_internal(&req.uri().to_string()) {
                        let _ = p.send_event(UserEvent::Ipc { from: Source::Chrome, msg: req.into_body() });
                    }
                }),
            &self.window,
            &self.surface,
        );
        // No command handler: claude.ai is a web page like any other. Of the browser's scripts it gets only the usage
        // tracker, which cannot send the browser anything.
        let tracker = format!(
            "window.__RM_CFG={};\n{}",
            json!({
                "claude": self.state.settings.claude_usage
                    && !self.state.settings.addon_off_sites.iter().any(|s| s == "claude.ai"),
            }),
            CLAUDE_USAGE_JS
        );
        let p = self.proxy.clone();
        let address: permissions::PageAddress = std::sync::Arc::new(std::sync::Mutex::new(ask::URL.to_string()));
        let shown = address.clone();
        let chat = attach(
            permissions::before_build(with_lang_args(WebViewBuilder::new()), self.site_rules.clone(), address)
                .with_bounds(rest)
                .with_url(ask::URL)
                .with_initialization_script(tracker.as_str())
                .with_on_page_load_handler(move |_, u: String| {
                    *shown.lock().unwrap_or_else(|e| e.into_inner()) = u;
                })
                .with_new_window_req_handler(move |u, _| {
                    // a sign-in window has to stay a window, to hand its answer back
                    if sign_in_popup(&u, ask::URL) {
                        NewWindowResponse::Allow
                    } else {
                        let _ = p.send_event(UserEvent::SignInTab(u));
                        NewWindowResponse::Deny
                    }
                }),
            &self.window,
            &self.surface,
        );
        permissions::after_build(&chat, self.site_rules.clone(), false, None, self.proxy.clone());
        AskPanel { head, chat, open: true }
    }

    /// A button of the panel: asks the page for its text. The answer comes back as UserEvent::AskText.
    fn ask_do(&mut self, kind: &str) {
        let Some(kind) = ask::Kind::parse(kind) else { return };
        let Some(t) = self.active_tab().filter(|t| !is_internal(&t.url)) else {
            self.ask_say("Open a web page first.");
            return;
        };
        let p = self.proxy.clone();
        let asked = t.view.evaluate_script_with_callback(ask::SCRIPT, move |answer| {
            let _ = p.send_event(UserEvent::AskText(kind, answer));
        });
        if asked.is_err() {
            self.ask_say("This page could not be read.");
        }
    }

    /// Puts the message on the clipboard and moves to the chat.
    fn ask_copy(&mut self, kind: ask::Kind, answer: &str) {
        let s = &self.state.settings;
        let lang = translate::target(&s.translate_target, &s.languages);
        let said = match ask::prompt(kind, answer, &lang) {
            Err(why) => why,
            Ok(text) => {
                if set_clipboard(&text) {
                    if let Some(a) = &self.ask {
                        let _ = a.chat.focus();
                    }
                    if cfg!(target_os = "macos") {
                        "Copied. Click in the box below, press Command+V, then send."
                    } else {
                        "Copied. Click in the box below, press Ctrl+V, then send."
                    }
                } else {
                    "The text could not be copied."
                }
            }
        };
        self.ask_say(said);
    }

    fn ask_say(&mut self, text: &str) {
        self.ask_note = text.to_string();
        if let Some(a) = &self.ask {
            let _ = a.head.evaluate_script(&format!("window.__ask&&window.__ask({})", json!(text)));
        }
    }

    // ------------------------------------------------------------ the logos on the tabs

    fn on_icon(&mut self, id: u32, uri: &str, body: String) {
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else { return };
        let Some(site) = passwords::site_origin(uri) else { return };
        if passwords::site_origin(&t.url).as_deref() != Some(site.as_str())
            || (t.icon_site == site && t.icon_asked == body)
        {
            return;
        }
        let list = favicon::parse(&body);
        if list.is_empty() {
            return;
        }
        // another site's logo must not stay while this one is fetched
        if t.icon_site != site {
            t.icon.clear();
        }
        t.icon_site = site;
        t.icon_asked = body.clone();
        if let Some(icon) = self.icons.get(&body) {
            t.icon = icon.clone();
            self.push_chrome();
            return;
        }
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let icon = favicon::fetch(&list).unwrap_or_default();
            let _ = p.send_event(UserEvent::IconReady(id, body, icon));
        });
    }

    // ------------------------------------------------------------ the menu for selected text

    fn on_select_menu(&mut self, tab: u32, uri: &str, body: &str) {
        if tab != self.active || self.sel_asked.is_some_and(|t| t.elapsed().as_millis() < 250) {
            return;
        }
        let Some(rest) = body.strip_prefix(SEL_PREFIX) else { return };
        let at_press = rest.split_once(',').map(|(x, y)| match y.split_once(',') {
            Some((y, "p")) => (x, y, true),
            _ => (x, y, false),
        });
        let (left, top, cw, ch) = self.content_rect();
        let Some(t) = self.tabs.iter().find(|t| t.id == tab) else { return };
        let from = passwords::site_origin(uri);
        let files = uri.starts_with("file:") && t.url.starts_with("file:");
        if !files && (from.is_none() || passwords::site_origin(&t.url) != from) {
            return;
        }
        if rest == "u" {
            if self.sel_asked.is_some_and(|at| at.elapsed() < Duration::from_millis(250)) {
                return;
            }
            self.sel_asked = Some(Instant::now());
            self.ask_source(false);
            return;
        }
        let Some((x, y, page)) = at_press else { return };
        let (Ok(x), Ok(y)) = (x.parse::<u16>(), y.parse::<u16>()) else { return };
        // the press is in the page's own units, which zoom makes larger or smaller
        let at = (left + (f64::from(x) * t.zoom).min(cw), top + (f64::from(y) * t.zoom).min(ch));
        if page {
            self.sel_at = at;
            self.sel_asked = Some(Instant::now());
            self.page_menu = true;
            self.picked = None;
            self.menu = None;
            self.open_popup(MenuKind::Context);
            return;
        }
        let p = self.proxy.clone();
        let asked = t.view.evaluate_script_with_callback(ask::SCRIPT, move |answer| {
            let _ = p.send_event(UserEvent::Selection(tab, answer));
        });
        if asked.is_ok() {
            self.sel_at = at;
            self.sel_asked = Some(Instant::now());
        }
    }

    fn on_selection(&mut self, tab: u32, answer: String) {
        if tab != self.active || selected(&answer).is_empty() {
            return;
        }
        self.menu = None;
        self.page_menu = false;
        self.picked = Some(answer);
        self.open_popup(MenuKind::Context);
    }

    /// A line of the menu was chosen. (The message comes from the menu's own view, never from a page.)
    fn sel_do(&mut self, what: &str) {
        let answer = self.picked.take();
        if answer.is_none() && !std::mem::take(&mut self.page_menu) {
            return;
        }
        let answer = answer.unwrap_or_default();
        self.menu = None;
        let text = selected(&answer);
        let Some((url, private)) = self.active_tab().map(|t| (t.url.clone(), t.private)) else { return };
        if let Some(t) = self.active_tab() {
            let _ = t.view.focus();
        }
        match what {
            "copy" => {
                set_clipboard(&text);
            }
            "link" => {
                set_clipboard(&ask::highlight_link(&url, &text));
            }
            "claude" => {
                if !self.ask.as_ref().is_some_and(|a| a.open) {
                    self.toggle_ask();
                }
                self.ask_copy(ask::Kind::About, &answer);
            }
            "search" => {
                let words: String = text.chars().take(300).collect();
                let to = self.search_url(&words);
                self.new_tab_with(to, private);
            }
            "translate" => {
                let s = &self.state.settings;
                let lang = translate::target(&s.translate_target, &s.languages);
                if let Some(to) = ask::translate_link(&text, translate::google_code(&lang).as_deref().unwrap_or("en")) {
                    self.new_tab_with(to, private);
                }
            }
            "print" => {
                if let Some(t) = self.active_tab() {
                    let _ = t.view.print();
                }
            }
            "reading" => {
                let dark = self.state.settings.theme == "Dark";
                if let Some(t) = self.active_tab() {
                    let _ = t.view.evaluate_script(&format!("({READER_JS}\n)(\"show\",{dark},0)"));
                }
            }
            "ads" => self.open_popup(MenuKind::Addons),
            "back" => self.run_js("history.back()"),
            "forward" => self.run_js("history.forward()"),
            "reload" => self.run_js("location.reload()"),
            "save" => self.ask_source(true),
            "source" => self.ask_source(false),
            "qr" => {
                let picture = pagetools::qr_png(&url).unwrap_or_default();
                self.qr = Some((url, picture));
                self.open_popup(MenuKind::Qr);
            }
            "inspect" => {
                if let Some(t) = self.active_tab() {
                    t.view.open_devtools();
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ page source, saved pages, QR code

    /// Reads the source of the page in front, to show it or to save it.
    fn ask_source(&mut self, save: bool) {
        let Some(t) = self.tabs.iter().find(|t| t.id == self.active) else { return };
        if is_internal(&t.url) {
            return;
        }
        let (id, url, p) = (t.id, t.url.clone(), self.proxy.clone());
        let asked = t.view.evaluate_script_with_callback(&pagetools::source_script(), move |answer| {
            let _ = p.send_event(UserEvent::Source(id, save, answer));
        });
        if asked.is_ok() {
            self.source_asked = Some((id, url));
        }
    }

    fn on_source(&mut self, tab: u32, save: bool, answer: String) {
        let Some((asked, url)) = self.source_asked.take() else { return };
        if asked != tab {
            return;
        }
        let Ok(text) = serde_json::from_str::<String>(&answer) else { return };
        let Some((title, private)) = self.tabs.iter().find(|t| t.id == tab).map(|t| (t.title.clone(), t.private))
        else {
            return;
        };
        if save {
            let name = if title.trim().is_empty() { "page".to_string() } else { title.chars().take(60).collect() };
            let name = dialogs::safe_file_name(&format!("{}.html", name.replace(['/', '\\'], " ")));
            self.keep_file(&name, text.as_bytes());
        } else {
            let id = self.new_tab_with(internal("source"), private);
            self.sources.insert(id, (url, text));
        }
    }

    /// Hands the source to the tab that shows it, once its page is there.
    fn fill_source(&self, id: u32) {
        let (Some((url, text)), Some(t)) = (self.sources.get(&id), self.tabs.iter().find(|t| t.id == id)) else {
            return;
        };
        let data = json!({ "url": url, "text": text, "theme": self.state.settings.theme });
        let _ = t.view.evaluate_script(&only_at(origin(), &format!("window.__src&&window.__src({data})")));
    }

    /// Puts a file the browser made into the downloads folder and on the Downloads list.
    fn keep_file(&mut self, name: &str, bytes: &[u8]) {
        let folder = download_folder(&self.state.settings.download_dir);
        let (name, status) = match pagetools::save_new(&folder, name, bytes) {
            Ok(name) => (name, "done"),
            Err(_) => (name.to_string(), "failed"),
        };
        self.state.downloads.insert(
            0,
            DownloadItem {
                name,
                time: now_human(),
                folder: folder.display().to_string(),
                status: status.into(),
                removed: false,
                phone_id: 0,
                op: 0,
                paused: false,
            },
        );
        self.state.downloads.truncate(500);
        self.state.save();
        self.push_all_pages();
        self.push_chrome();
        // show where it went
        self.menu = None;
        self.open_popup(MenuKind::Downloads);
    }

    fn menu_rect(&self) -> Rect {
        let (w, h) = self.size();
        match self.menu_kind {
            MenuKind::Main => {
                let top = if self.state.settings.vertical_tabs { BAR_H } else { TAB_H + BAR_H };
                let mw = MENU_W.min(w - 16.0);
                let mh = MENU_H.min(h - top - 8.0);
                rect(w - mw - 8.0, top, mw, mh)
            }
            MenuKind::Tabs => rect(8.0, TAB_H, TABS_W.min(w - 16.0), TABS_H.min(h - TAB_H - 8.0)),
            MenuKind::Site => {
                let top = if self.state.settings.vertical_tabs { BAR_H } else { TAB_H + BAR_H };
                let mw = SITE_W.min(w - 16.0);
                rect((self.site_x - 6.0).min(w - mw - 8.0).max(8.0), top - 4.0, mw, self.site_h.min(h - top - 8.0))
            }
            MenuKind::Downloads | MenuKind::Addons => {
                let top = if self.state.settings.vertical_tabs { BAR_H } else { TAB_H + BAR_H };
                let mw = 340.0_f64.min(w - 16.0);
                // the heading and the last line, and a row for each entry
                let rows = if self.menu_kind == MenuKind::Addons {
                    6 + self.site_of_active().is_some() as usize
                } else {
                    self.state.downloads.len().clamp(1, BUBBLE_DOWNLOADS)
                };
                rect(w - mw - 8.0, top, mw, (92.0 + rows as f64 * 52.0).min(h - top - 8.0))
            }
            MenuKind::Fill => {
                let (x, y, bw, bh) = self.fill_box;
                rect(x, y, bw.min(w - 16.0), bh.min((h - y - 8.0).max(60.0)))
            }
            MenuKind::SavePw => {
                let top = if self.state.settings.vertical_tabs { BAR_H } else { TAB_H + BAR_H };
                let mw = 360.0_f64.min(w - 16.0);
                rect(w - mw - 8.0, top, mw, 210.0_f64.min(h - top - 8.0))
            }
            MenuKind::Translate => {
                let top = if self.state.settings.vertical_tabs { BAR_H } else { TAB_H + BAR_H };
                let mw = 360.0_f64.min(w - 16.0);
                rect(w - mw - 8.0, top, mw, 276.0_f64.min(h - top - 8.0))
            }
            MenuKind::TabMenu => {
                let (x, y) = self.sel_at;
                let (mw, mh) = (TABMENU_W.min(w - 8.0), TABMENU_H.min(h - 8.0));
                let left = x.min(w - mw - 4.0).max(4.0);
                let top = if y + mh > h - 4.0 { (h - mh - 4.0).max(4.0) } else { y };
                rect(left, top, mw, mh)
            }
            MenuKind::Context => {
                let (x, y) = self.sel_at;
                let tall = if self.page_menu { CTX_PAGE_H } else { CTX_H };
                let (mw, mh) = (CTX_W.min(w - 8.0), tall.min(h - 8.0));
                // to the left of the press, or above it, where the window ends
                let left = x.min(w - mw - 4.0).max(4.0);
                let top = if y + mh > h - 4.0 { (y - mh).max(4.0) } else { y };
                rect(left, top, mw, mh)
            }
            MenuKind::Qr => {
                let top = if self.state.settings.vertical_tabs { BAR_H } else { TAB_H + BAR_H };
                let mw = 300.0_f64.min(w - 16.0);
                rect(w - mw - 8.0, top, mw, 400.0_f64.min(h - top - 8.0))
            }
            MenuKind::Omni => {
                let (x, y, ow) = self.omni.at;
                let want = self.omni.rows.len() as f64 * OMNI_ROW + OMNI_PAD;
                rect(x, y, ow.min(w - x - 4.0), want.min((h - y - 8.0).max(OMNI_ROW + OMNI_PAD)))
            }
        }
    }

    fn tabs_json(&self) -> Value {
        Value::Array(
            self.tabs
                .iter()
                .map(|t| {
                    // a source tab shows the picture of the site it is the source of
                    let of = self.sources.get(&t.id).filter(|_| t.url.starts_with(&internal("source")));
                    let site = passwords::site_origin(of.map_or(t.url.as_str(), |(u, _)| u.as_str()));
                    let icon = self
                        .tabs
                        .iter()
                        .filter(|o| o.id == t.id || of.is_some())
                        .find(|o| !o.icon.is_empty() && site.as_deref() == Some(o.icon_site.as_str()))
                        .map_or("", |o| o.icon.as_str());
                    json!({
                        "id": t.id, "title": t.title,
                        "url": of.map_or_else(|| display(&t.url), |(u, _)| format!("view-source:{u}")),
                        "private": t.private, "active": t.id == self.active,
                        "icon": icon,
                        "tr": t.tr.button(),
                        "loading": is_loading(t.loading),
                        "pinned": t.pinned
                    })
                })
                .collect(),
        )
    }

    /// The popup (the menu, or the tab search list) is made each time it opens. A web view made after the tabs
    /// sits on top of them; one made before them would be hidden behind the page.
    fn open_popup(&mut self, kind: MenuKind) {
        if self.menu.is_some() {
            return;
        }
        self.card = None;
        self.menu_kind = kind;
        let theme = self.state.settings.theme.clone();
        let (url, init) = match kind {
            MenuKind::Main => {
                let zoom = self.active_tab().map(|t| (t.zoom * 100.0).round() as i32).unwrap_or(100);
                // The add-ons item: the site of this page (empty on the browser's own pages), whether the add-ons
                // are paused on it, and how many things they blocked on it.
                let site = self.site_of_active();
                let paused = site.as_deref().map(|h| self.paused_at(h).is_some()).unwrap_or(false);
                let blocked = self.active_tab().map(|t| t.blocked).unwrap_or(0);
                // The "Translate page" item: only when Google Translate is on and this page can be translated.
                let can_tr = self.state.settings.use_translate
                    && self.active_tab().map(|t| translate::can_translate(&t.url)).unwrap_or(false);
                let url = format!(
                    "{}#zoom={}&sync={}&theme={}&upd={}&site={}&paused={}&blocked={}&tr={}&pdf={}",
                    internal("menu"),
                    zoom,
                    self.state.backup.provider.is_some() as u8,
                    theme,
                    matches!(self.update, Status::Ready { .. }) as u8,
                    site.unwrap_or_default(),
                    paused as u8,
                    blocked,
                    can_tr as u8,
                    self.state.settings.pdf_editor as u8
                );
                (url, String::new())
            }
            MenuKind::Tabs => {
                (format!("{}#theme={}", internal("tabsearch"), theme), format!("window.__TABS={};", self.tabs_json()))
            }
            MenuKind::Downloads | MenuKind::Addons | MenuKind::Site => {
                (format!("{}#theme={}", internal("bubble"), theme), format!("window.__B={};", self.bubble_json(kind)))
            }
            MenuKind::Qr => {
                use base64::Engine;
                let Some((address, picture)) = &self.qr else { return };
                let img = if picture.is_empty() {
                    String::new()
                } else {
                    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(picture))
                };
                let data = json!({ "url": address, "img": img });
                (format!("{}#theme={}", internal("qr"), theme), format!("window.__QR={data};"))
            }
            MenuKind::TabMenu => {
                let id = self.tab_menu;
                let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
                let data = json!({
                    "tab": true,
                    "pinned": self.tabs[i].pinned,
                    "others": self.tabs.iter().any(|t| t.id != id && !t.pinned),
                    "right": self.tabs[i + 1..].iter().any(|t| !t.pinned),
                    "reopen": !self.closed.is_empty(),
                    "mac": cfg!(target_os = "macos")
                });
                (format!("{}#theme={}", internal("context"), theme), format!("window.__SEL={data};"))
            }
            MenuKind::Context if self.page_menu => {
                let web = self.active_tab().is_some_and(|t| t.url.starts_with("http"));
                let data = json!({ "page": true, "web": web, "mac": cfg!(target_os = "macos") });
                (format!("{}#theme={}", internal("context"), theme), format!("window.__SEL={data};"))
            }
            MenuKind::Context => {
                let Some(text) = self.picked.as_deref().map(selected) else { return };
                let mut short: String = text.chars().take(24).collect();
                if text.chars().count() > 24 {
                    short.push('…');
                }
                let s = &self.state.settings;
                let lang = if s.use_translate {
                    translate::name(&translate::target(&s.translate_target, &s.languages))
                } else {
                    String::new()
                };
                let engine = match s.engine.as_str() {
                    e @ ("Bing" | "Ecosia" | "DuckDuckGo") => e,
                    _ => "Google",
                };
                let data = json!({ "q": short, "engine": engine, "lang": lang, "mac": cfg!(target_os = "macos") });
                (format!("{}#theme={}", internal("context"), theme), format!("window.__SEL={data};"))
            }
            // These are opened by open_pw_popup.
            MenuKind::Fill | MenuKind::SavePw | MenuKind::Translate | MenuKind::Omni => return,
        };
        let p = self.proxy.clone();
        let mut builder = with_lang_args(WebViewBuilder::new())
            .with_bounds(self.menu_rect())
            .with_url(url)
            .with_custom_protocol("app".into(), |_, req| serve(&req))
            .with_ipc_handler(move |req: Request<String>| {
                if is_internal(&req.uri().to_string()) {
                    let _ = p.send_event(UserEvent::Ipc { from: Source::Menu, msg: req.into_body() });
                }
            });
        if !init.is_empty() {
            builder = builder.with_initialization_script(init.as_str());
        }
        let view = attach(builder, &self.window, &self.surface);
        let _ = view.focus();
        self.menu = Some(view);
    }

    /// Opens the popup, or closes it when it is already open.
    fn toggle_popup(&mut self, kind: MenuKind) {
        // The press that came just before this click already closed an open popup; do not reopen the same one.
        if self.menu_closed.map(|(t, k)| k == kind && t.elapsed().as_millis() < 300).unwrap_or(false) {
            return;
        }
        if self.menu.is_some() {
            self.menu = None;
        } else {
            self.open_popup(kind);
        }
    }

    /// Closes the popup because the user clicked somewhere else.
    fn dismiss_menu(&mut self) {
        self.card = None;
        if self.menu.take().is_some() {
            self.menu_closed = Some((Instant::now(), self.menu_kind));
            // "Save password?" was closed without an answer: the login is not kept.
            if self.menu_kind == MenuKind::SavePw {
                self.pending_pw = None;
            }
            // "Translate this page?" was closed without an answer: nothing is sent anywhere.
            if self.menu_kind == MenuKind::Translate {
                self.pending_tr = None;
            }
        }
    }

    // ------------------------------------------------------------ the card under a tab

    /// Takes a picture of the page on the screen, for its tab's card. Not of the browser's own pages.
    fn snap(&mut self) {
        let s = &self.state.settings;
        if !s.hover_cards || s.vertical_tabs || self.window.is_minimized() {
            return;
        }
        if self.snapped.is_some_and(|t| t.elapsed() < Duration::from_millis(800)) {
            return;
        }
        let Some(t) = self.tabs.iter().find(|t| t.id == self.active) else { return };
        if is_internal(&t.url) {
            return;
        }
        let Some(site) = passwords::site_origin(&t.url) else { return };
        let (id, p) = (t.id, self.proxy.clone());
        thumb::capture(&t.view, move |picture| {
            let _ = p.send_event(UserEvent::Thumb(id, site, picture));
        });
        self.snapped = Some(Instant::now());
    }

    /// Shows the card for the tab the pointer rests on: its title, its site and, for a tab that is not on the screen,
    /// the picture taken when it was. The card is a view of its own, because the toolbar's view ends above the page.
    fn show_card(&mut self, id: u32, v: &Value) {
        let s = &self.state.settings;
        if !s.hover_cards || s.vertical_tabs || self.menu.is_some() {
            return;
        }
        let theme = s.theme.clone();
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let same_site = passwords::site_origin(&t.url).as_deref() == Some(t.thumb_site.as_str());
        let picture = if id != self.active && !is_internal(&t.url) && same_site { t.thumb.as_str() } else { "" };
        let (w, _) = self.size();
        let (_, _, cw, ch) = self.content_rect();
        let shot = if picture.is_empty() { 0.0 } else { (CARD_W * ch / cw.max(1.0)).min(CARD_SHOT) };
        let x = v["x"].as_f64().unwrap_or(8.0).min(w - CARD_W - 4.0).max(4.0);
        let place = rect(x, TAB_H - 2.0, CARD_W, CARD_HEAD + shot);
        let data = json!({
            "title": v["title"].as_str().unwrap_or(""),
            "host": v["host"].as_str().unwrap_or(""),
            "img": picture,
        });
        if let Some((shown, view)) = &mut self.card {
            *shown = id;
            let _ = view.set_bounds(place);
            let _ = view.evaluate_script(&format!("window.__C={data};window.__card&&window.__card(window.__C)"));
            return;
        }
        let builder = with_lang_args(WebViewBuilder::new())
            .with_bounds(place)
            .with_url(format!("{}#theme={}", internal("card"), theme))
            .with_focused(false)
            .with_custom_protocol("app".into(), |_, req| serve(&req))
            .with_initialization_script(format!("window.__C={data};").as_str());
        self.card = Some((id, attach(builder, &self.window, &self.surface)));
    }

    // ------------------------------------------------------------ tabs

    fn new_tab_with(&mut self, url: String, private: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let (x, y, cw, ch) = self.content_rect();
        let zoom = self.state.settings.page_zoom as f64 / 100.0;
        let view = self.build_view(id, url.clone(), private, rect(x, y, cw, ch), zoom);
        let baked = self.addons_gen;
        let web = url.clone();
        // next to the tab the person is on, not at the far end
        let at = self.tabs.iter().position(|t| t.id == self.active).map_or(self.tabs.len(), |i| i + 1);
        let at = at.max(self.pinned_count());
        self.tabs.insert(
            at,
            Tab {
                id,
                view,
                url,
                title: String::new(),
                private,
                zoom,
                baked,
                blocked: 0,
                tr: translate::TabTr::default(),
                loading: None,
                opener: None,
                icon: String::new(),
                icon_site: String::new(),
                icon_asked: String::new(),
                thumb: String::new(),
                thumb_site: String::new(),
                shown: false,
                downloads: 0,
                pinned: false,
                web,
            },
        );
        self.select(id);
        id
    }

    /// A new tab that does not take the screen: the person keeps reading the page they are on.
    fn new_background_tab(&mut self, url: String) {
        let id = self.next_id;
        self.next_id += 1;
        let (x, y, cw, ch) = self.content_rect();
        let zoom = self.state.settings.page_zoom as f64 / 100.0;
        let view = self.build_view(id, url.clone(), false, rect(x, y, cw, ch), zoom);
        let baked = self.addons_gen;
        let web = url.clone();
        self.tabs.push(Tab {
            id,
            view,
            url,
            title: String::new(),
            private: false,
            zoom,
            baked,
            blocked: 0,
            tr: translate::TabTr::default(),
            loading: None,
            opener: None,
            icon: String::new(),
            icon_site: String::new(),
            icon_asked: String::new(),
            thumb: String::new(),
            thumb_site: String::new(),
            shown: false,
            downloads: 0,
            pinned: false,
            web,
        });
        // layout() hides every tab that is not the active one.
        self.layout();
        self.push_chrome();
    }

    /// Copies the download and site settings to where the web views' callbacks can read them.
    fn sync_dl_prefs(&self) {
        let s = &self.state.settings;
        *self.site_rules.lock().unwrap_or_else(|e| e.into_inner()) = sites::Rules::from(s);
        let mut g = self.dl_prefs.lock().unwrap_or_else(|e| e.into_inner());
        g.dir = s.download_dir.clone();
        g.ask = s.ask_download_location;
    }

    /// The add-on script with the settings as they are now. A tab keeps the copy it was made with.
    fn addon_script(&self) -> String {
        let s = &self.state.settings;
        let cfg = json!({
            "ads": s.block_ads, "trk": s.block_trackers, "pop": s.block_popups,
            "cookies": s.hide_cookie_popups, "dark": s.dark_pages, "claude": s.claude_usage,
            "off": s.addon_off_sites.iter().map(String::as_str).chain(AUTH_HOSTS).collect::<Vec<_>>(),
        });
        let list = serde_json::to_string(BLOCKLIST).unwrap_or_else(|_| "\"\"".to_string());
        format!("window.__RM_CFG={};window.__RM_LIST={};\n{}\n;{}", cfg, list, ADDONS_JS, CLAUDE_USAGE_JS)
    }

    /// The add-on settings changed.
    fn bump_addons(&mut self) {
        self.addons_gen += 1;
        self.sync_blocker();
    }

    /// Tells the blocker outside the page (adblock.rs) how the switches are set.
    fn sync_blocker(&self) {
        let s = &self.state.settings;
        adblock::set(adblock::Switches {
            ads: s.block_ads,
            trackers: s.block_trackers,
            popups: s.block_popups,
            off: s.addon_off_sites.iter().map(String::as_str).chain(AUTH_HOSTS).map(str::to_lowercase).collect(),
        });
    }

    /// The language settings as a script: what navigator.language says (only for a list the person changed), whether
    /// text fields are spell checked, and whether the page looks at its own language to offer a translation.
    fn lang_script(&self) -> String {
        let s = &self.state.settings;
        let langs = if translate::is_default(&s.languages) { Value::Null } else { json!(s.languages) };
        format!(
            "window.__RM_LANG={};\n{}",
            json!({ "langs": langs, "spell": s.spell_check, "tr": s.use_translate }),
            LANG_JS
        )
    }

    /// Makes the web view of one tab: for a new tab, and again when a tab has to be remade (see rebuild_tab).
    fn build_view(&self, id: u32, url: String, private: bool, bounds: Rect, zoom: f64) -> WebView {
        #[cfg(not(windows))]
        let p_done = self.proxy.clone();
        let (p_ipc, p_title, p_url, p_win, p_dl) =
            (self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        self.sync_blocker();
        let dl_prefs = self.dl_prefs.clone();
        let addons = self.addon_script();
        let lang = self.lang_script();
        let video_js = format!("window.__RM_VID={};\n{}", json!({ "ui": self.state.settings.ui_language }), VIDEO_JS);
        let address: permissions::PageAddress = std::sync::Arc::new(std::sync::Mutex::new(url.clone()));
        let shown = address.clone();
        let shown_nav = address.clone();
        let opened_from = address.clone();
        // has this view shown a page of its own yet?
        let arrived = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let arrived_load = arrived.clone();
        let builder =
            permissions::before_build(with_lang_args(WebViewBuilder::new()), self.site_rules.clone(), address)
                .with_bounds(bounds)
                .with_url(url)
                .with_incognito(private)
                .with_custom_protocol("app".into(), |_, req| serve(&req))
                .with_custom_protocol("rmpdf".into(), |_, req| serve_pdf(&req))
                // Only the browser's own pages may send commands.
                .with_ipc_handler(move |req: Request<String>| {
                    let sender = req.uri().to_string();
                    if req.body().starts_with(PDF_PREFIX) && crate::textutil::is_on_origin(&sender, pdf_origin()) {
                        let _ = p_ipc.send_event(UserEvent::PdfPage(id, req.into_body()));
                    } else if is_internal(&sender) {
                        let _ = p_ipc.send_event(UserEvent::Ipc { from: Source::Page(id), msg: req.into_body() });
                    } else {
                        match req.body().as_str() {
                            DISMISS => {
                                let _ = p_ipc.send_event(UserEvent::CloseMenu);
                            }
                            NEXT_TAB => {
                                let _ = p_ipc.send_event(UserEvent::TabKey(id, false));
                            }
                            PREV_TAB => {
                                let _ = p_ipc.send_event(UserEvent::TabKey(id, true));
                            }
                            // Ctrl+T and the like: the secret in it is checked by tab_key.
                            body if body.starts_with(TAB_KEY_PREFIX) && body.len() < 96 => {
                                let _ = p_ipc.send_event(UserEvent::TabCommand(id, body.to_string()));
                            }
                            PAGE_CLOSE => {
                                let _ = p_ipc.send_event(UserEvent::PageClose(id));
                            }
                            // The add-ons report a count: only a short message with a plain number is read.
                            body if body.starts_with(BLOCKED_PREFIX) && body.len() < 48 => {
                                let n = body[BLOCKED_PREFIX.len()..].trim_end_matches('}').parse::<u32>().unwrap_or(0);
                                let _ = p_ipc.send_event(UserEvent::Blocked(id, n.min(99_999)));
                            }
                            // Where the page's logo is: what is done with it is decided by on_icon.
                            body if body.starts_with(favicon::PREFIX) && body.len() < favicon::MAX_MESSAGE => {
                                let _ = p_ipc.send_event(UserEvent::Icon(id, req.uri().to_string(), body.to_string()));
                            }
                            // Selected text was right-clicked: only the place is in the message.
                            body if body.starts_with(SEL_PREFIX) && body.len() < 40 => {
                                let _ = p_ipc.send_event(UserEvent::SelectMenu(
                                    id,
                                    req.uri().to_string(),
                                    body.to_string(),
                                ));
                            }
                            // The Download button on a video: what it may ask for is decided by on_web_video.
                            body if body.starts_with(videolink::PREFIX) && body.len() < videolink::MAX_MESSAGE => {
                                let _ =
                                    p_ipc.send_event(UserEvent::WebVideo(id, req.uri().to_string(), body.to_string()));
                            }
                            // Logins and addresses: what is read is decided by on_web_pw, which also checks which page
                            // sent it (the address comes from the web view, not from the message).
                            body if body.starts_with(passwords::WEB_PREFIX) && body.len() < 4096 => {
                                let _ = p_ipc.send_event(UserEvent::WebPw(id, req.uri().to_string(), body.to_string()));
                            }
                            // Which language the page is in, what it is doing, and the text it wants translated: what is
                            // done with it is decided by on_web_tr, which also checks which page sent it.
                            body if ((body.starts_with(translate::WEB_PREFIX)
                                || body.starts_with(translate::STATUS_PREFIX))
                                && body.len() < 400)
                                || (body.starts_with(translate::TEXT_PREFIX)
                                    && body.len() < translate::MAX_MESSAGE) =>
                            {
                                let _ = p_ipc.send_event(UserEvent::WebTr(id, req.uri().to_string(), body.to_string()));
                            }
                            _ => {}
                        }
                    }
                })
                .with_initialization_script(PAGE_JS)
                .with_initialization_script(tab_keys_js())
                .with_initialization_script(addons.as_str())
                .with_initialization_script(lang.as_str())
                .with_initialization_script(PAGETR_JS)
                .with_initialization_script(AUTOFILL_JS)
                // in frames too: many videos are embedded players
                .with_initialization_script_for_main_only(video_js.as_str(), false)
                .with_initialization_script(SELMENU_JS)
                .with_initialization_script(FAVICON_JS)
                .with_devtools(true)
                .with_document_title_changed_handler(move |t| {
                    let _ = p_title.send_event(UserEvent::Title(id, t));
                })
                .with_on_page_load_handler(move |event: PageLoadEvent, u: String| {
                    *shown.lock().unwrap_or_else(|e| e.into_inner()) = u.clone();
                    let started = matches!(event, PageLoadEvent::Started);
                    if !started && !u.is_empty() && u != "about:blank" {
                        arrived_load.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    let _ = p_url.send_event(UserEvent::Loading(id, started && !is_internal(&u)));
                    if started && !u.is_empty() && u != "about:blank" {
                        let _ = p_url.send_event(UserEvent::Shown(id));
                    }
                    let _ = p_url.send_event(UserEvent::Url(id, u));
                })
                // target=_blank links and window.open open a new tab. A sign-in window stays a window.
                .with_new_window_req_handler(move |u, _| {
                    let page = opened_from.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    if sign_in_popup(&u, &page) {
                        return NewWindowResponse::Allow;
                    }
                    let _ = p_win.send_event(UserEvent::OpenTab(id, u));
                    NewWindowResponse::Deny
                })
                // The web view suggests a file name; the folder is the one in the settings. With "ask where to save" a
                // Save As window opens first (this waits for it: the window of the browser is busy until it is closed).
                .with_download_started_handler(move |u: String, path: &mut PathBuf| {
                    let suggested = if path.is_dir() {
                        None
                    } else {
                        path.file_name().and_then(|n| n.to_str()).map(str::to_string)
                    };
                    let name = dialogs::safe_file_name(&suggested.unwrap_or_else(|| url_file_name(&u)));
                    let (dir, ask) = {
                        let g = dl_prefs.lock().unwrap_or_else(|e| e.into_inner());
                        (g.dir.clone(), g.ask)
                    };
                    let folder = download_folder(&dir);
                    let mut target = folder.join(&name);
                    // Windows asks in dlctl, without stopping the browser while the window is open
                    if ask && cfg!(windows) {
                        *path = target;
                        return true;
                    }
                    if ask {
                        match dialogs::pick_save(&folder, &name) {
                            Ok(Some(chosen)) => target = chosen,
                            // The Save As window was closed: no download.
                            Ok(None) => {
                                let _ = p_dl.send_event(UserEvent::DownloadCancelled(id));
                                return false;
                            }
                            // No window could be shown: save in the folder instead of losing the download.
                            Err(_) => {}
                        }
                    }
                    let file = target.file_name().and_then(|n| n.to_str()).unwrap_or(&name).to_string();
                    let saved_in = target.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                    *path = target;
                    let _ = p_dl.send_event(UserEvent::Download(id, file, saved_in));
                    true
                });
        // Windows says how a download ended in dlctl instead: there a pause would look like a failure to this one.
        #[cfg(not(windows))]
        let builder = builder.with_download_completed_handler(move |_u: String, p: Option<PathBuf>, ok: bool| {
            let path = p.map(|p| p.to_string_lossy().to_string());
            let _ = p_done.send_event(UserEvent::DownloadDone(id, None, path, ok));
        });
        // Where the tab goes. A tab a page opened is judged by the page that opened it until it has shown its own.
        // Windows also says "started" only once the answer arrives; this says it as soon as the address is asked for.
        let (p_nav, here, opener) = (self.proxy.clone(), shown_nav, self.popup_from.clone());
        let builder = builder.with_navigation_handler(move |u: String| {
            let from = match &opener {
                Some(o) if !arrived.load(std::sync::atomic::Ordering::Relaxed) => o.clone(),
                _ => here.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            };
            if adblock::blocked_jump(&u, &from) {
                let _ = p_nav.send_event(UserEvent::PopupBlocked(id));
                return false;
            }
            #[cfg(windows)]
            let _ = p_nav.send_event(UserEvent::Loading(id, !is_internal(&u)));
            true
        });
        let view = attach(builder, &self.window, &self.surface);
        permissions::after_build(&view, self.site_rules.clone(), private, Some(id), self.proxy.clone());
        let prefs = self.dl_prefs.clone();
        dlctl::watch(&view, id, move || prefs.lock().unwrap_or_else(|e| e.into_inner()).ask, self.proxy.clone());
        netblock::watch(&view);
        if (zoom - 1.0).abs() > 0.001 {
            let _ = view.zoom(zoom);
        }
        view
    }

    /// Makes the web view of a tab again, so it carries the add-on settings as they are now. The page loads again.
    /// (Private tabs are left alone: remaking one could end its private session.)
    fn rebuild_tab(&mut self, id: u32, url: Option<String>) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        if url.is_none() && self.tabs[i].downloads > 0 {
            return;
        }
        let url = url.unwrap_or_else(|| self.tabs[i].url.clone());
        let (x, y, cw, ch) = self.content_rect();
        let (private, zoom) = (self.tabs[i].private, self.tabs[i].zoom);
        let view = self.build_view(id, url.clone(), private, rect(x, y, cw, ch), zoom);
        let baked = self.addons_gen;
        let t = &mut self.tabs[i];
        t.view = view;
        t.url = url;
        t.baked = baked;
        t.blocked = 0;
        // A new web view shows a new page. The number keeps going up so that answers for the old one are dropped.
        let run = t.tr.run.wrapping_add(1);
        t.tr = translate::TabTr::default();
        t.tr.run = run;
    }

    /// True when the tab's web view was made before the last change to the add-on settings.
    fn stale(&self, id: u32) -> bool {
        let current = self.addons_gen;
        self.tabs.iter().any(|t| t.id == id && t.baked != current && !t.private)
    }

    /// Loads an address in a tab. A tab that is out of date with the add-on settings is made again with it.
    fn load_in(&mut self, id: u32, url: String) {
        if self.stale(id) && !is_internal(&url) {
            self.rebuild_tab(id, Some(url));
        } else if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.url = url.clone();
            t.blocked = 0;
            let _ = t.view.load_url(&url);
        }
    }

    /// The site of the page in the current tab, for the "pause add-ons on this site" item. None for the browser's own pages.
    fn site_of_active(&self) -> Option<String> {
        let t = self.active_tab()?;
        if is_internal(&t.url) {
            return None;
        }
        let u = url::Url::parse(&t.url).ok()?;
        if !matches!(u.scheme(), "http" | "https") {
            return None;
        }
        crate::state::clean_site(u.host_str()?)
    }

    /// The place in the paused list that covers this site (the site itself or a parent such as example.com).
    fn paused_at(&self, host: &str) -> Option<usize> {
        self.state.settings.addon_off_sites.iter().position(|o| host == o || host.ends_with(&format!(".{o}")))
    }

    /// Menu item: pause the add-ons on the site in this tab, or turn them back on. The page loads again.
    fn toggle_site_addons(&mut self) {
        let Some(host) = self.site_of_active() else { return };
        match self.paused_at(&host) {
            Some(i) => {
                self.state.settings.addon_off_sites.remove(i);
            }
            None => {
                let list = &mut self.state.settings.addon_off_sites;
                list.push(host);
                list.truncate(200);
            }
        }
        self.bump_addons();
        self.state.save();
        let id = self.active;
        self.rebuild_tab(id, None);
        self.push_all_pages();
    }

    fn select(&mut self, id: u32) {
        self.active = id;
        // A tab made before an add-on setting changed is made again now, as it comes to the front.
        if self.stale(id) && self.tabs.iter().any(|t| t.id == id && !is_internal(&t.url)) {
            self.rebuild_tab(id, None);
        }
        self.recent.retain(|&x| x != id);
        self.recent.insert(0, id);
        self.recent.truncate(30);
        self.menu = None;
        self.card = None;
        self.layout();
        self.push_chrome();
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            let _ = t.view.focus();
        }
    }

    fn close_tab(&mut self, id: u32) {
        let mut pinned = false;
        if let Some((at, t)) = self.tabs.iter().enumerate().find(|(_, t)| t.id == id) {
            pinned = t.pinned;
            // private tabs are never remembered
            if !t.private && !t.url.is_empty() && t.url != "about:blank" && t.url != internal("newtab") {
                self.closed.push(ClosedTab { url: t.url.clone(), at, pinned });
                if self.closed.len() > CLOSED_KEPT {
                    self.closed.remove(0);
                }
            }
        }
        self.drop_tab(id);
        if pinned {
            self.save_pins();
        }
    }

    fn pinned_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.pinned).count()
    }

    fn mark_pinned(&mut self, id: u32) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.pinned = true;
        }
        self.push_chrome();
    }

    /// The pinned tabs are kept for the next start.
    fn save_pins(&mut self) {
        let pins: Vec<String> = self
            .tabs
            .iter()
            .filter(|t| t.pinned && !t.private && t.web.starts_with("http") && !is_internal(&t.web))
            .map(|t| t.web.clone())
            .collect();
        if pins != self.state.pinned_tabs {
            self.state.pinned_tabs = pins;
            self.state.save();
        }
    }

    /// Puts a tab at place `to` of the row. Pinned tabs stay at the front.
    fn move_tab(&mut self, id: u32, to: usize) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let tab = self.tabs.remove(i);
        let pins = self.pinned_count();
        let to = if tab.pinned { to.min(pins) } else { to.clamp(pins, self.tabs.len()) };
        self.tabs.insert(to, tab);
        self.push_chrome();
        self.save_pins();
    }

    /// Puts tab `id` right after tab `after`.
    fn move_after(&mut self, id: u32, after: u32) {
        if let Some(i) = self.tabs.iter().filter(|t| t.id != id).position(|t| t.id == after) {
            self.move_tab(id, i + 1);
        }
    }

    /// Pinning puts the tab after the other pinned ones; unpinning, right after the last pinned one.
    fn set_pinned(&mut self, id: u32, on: bool) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let mut tab = self.tabs.remove(i);
        tab.pinned = on;
        let at = self.pinned_count();
        self.tabs.insert(at, tab);
        self.push_chrome();
        self.save_pins();
    }

    fn reopen_tab(&mut self) {
        let Some(c) = self.closed.pop() else { return };
        let id = self.new_tab_with(c.url, false);
        if c.pinned {
            self.mark_pinned(id);
        }
        self.move_tab(id, c.at);
    }

    /// Ctrl+T, Ctrl+W, Ctrl+Shift+T and Ctrl+1 to 9, from the toolbar or a page (see TAB_KEYS_JS).
    fn tab_key(&mut self, v: &Value) {
        if v["kt"].as_str() != Some(key_token()) {
            return;
        }
        match v["do"].as_str().unwrap_or("") {
            "new" => {
                self.new_tab_with(internal("newtab"), false);
            }
            "close" => self.close_tab(self.active),
            "reopen" => self.reopen_tab(),
            n => {
                let Ok(n @ 1..=9) = n.parse::<usize>() else { return };
                // 9 is the last tab, however many there are
                let tab = if n == 9 { self.tabs.last() } else { self.tabs.get(n - 1) };
                if let Some(id) = tab.map(|t| t.id) {
                    self.select(id);
                }
            }
        }
    }

    /// A line of a tab's menu was chosen. (The message comes from the menu's own view, never from a page.)
    fn tab_do(&mut self, what: &str) {
        self.menu = None;
        let id = self.tab_menu;
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let (url, private, pinned) = (self.tabs[i].url.clone(), self.tabs[i].private, self.tabs[i].pinned);
        match what {
            "newRight" | "duplicate" => {
                let (url, private) = if what == "duplicate" { (url, private) } else { (internal("newtab"), false) };
                let new = self.new_tab_with(url, private);
                self.move_after(new, id);
            }
            "reload" => {
                let _ = self.tabs[i].view.evaluate_script("location.reload()");
            }
            "pin" | "unpin" => self.set_pinned(id, !pinned),
            "close" => self.close_tab(id),
            "others" | "right" => {
                let from = if what == "right" { i + 1 } else { 0 };
                let gone: Vec<u32> =
                    self.tabs[from..].iter().filter(|t| t.id != id && !t.pinned).map(|t| t.id).collect();
                if gone.contains(&self.active) {
                    self.select(id);
                }
                for g in gone {
                    self.close_tab(g);
                }
            }
            "reopen" => self.reopen_tab(),
            _ => {}
        }
    }

    /// Takes a tab away (close_tab remembers it first).
    fn drop_tab(&mut self, id: u32) {
        self.card = None;
        if self.note.as_ref().is_some_and(|n| n.tab == Some(id)) {
            self.answer_note(None);
        }
        self.sources.remove(&id);
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        if self.tabs[i].downloads > 0 {
            // a download may need the web view: the tab leaves the row, its page stops, the view stays for now
            let _ = self.tabs[i].view.load_url("about:blank");
            self.park_tab(id);
            return;
        }
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.new_tab_with(internal("newtab"), false);
        } else if self.active == id {
            let next = self.tabs[i.min(self.tabs.len() - 1)].id;
            self.select(next);
        } else {
            self.push_chrome();
        }
    }

    /// Takes a tab out of the tab row without closing its web view yet: a download it started could be cancelled
    /// with it. The view is hidden, and dropped when its downloads have ended (or, without one, a minute later).
    fn park_tab(&mut self, id: u32) {
        if self.note.as_ref().is_some_and(|n| n.tab == Some(id)) {
            self.answer_note(None);
        }
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let tab = self.tabs.remove(i);
        let _ = tab.view.set_visible(false);
        let opener = tab.opener;
        self.parked.push((tab, Instant::now()));
        if self.tabs.is_empty() {
            self.new_tab_with(internal("newtab"), false);
        } else if self.active == id {
            // back to the page the person was on
            let next = opener
                .filter(|o| self.tabs.iter().any(|t| t.id == *o))
                .unwrap_or_else(|| self.tabs[i.min(self.tabs.len() - 1)].id);
            self.select(next);
        } else {
            self.push_chrome();
        }
    }

    /// A download of this tab started. A tab that was opened just for it (nothing was ever shown in it) goes.
    fn tab_download_started(&mut self, id: u32) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.downloads += 1;
            if t.opener.is_some() && !t.shown {
                self.park_tab(id);
            }
        } else if let Some((t, _)) = self.parked.iter_mut().find(|(t, _)| t.id == id) {
            t.downloads += 1;
        }
    }

    fn tab_download_ended(&mut self, id: u32) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.downloads = t.downloads.saturating_sub(1);
        } else if let Some(i) = self.parked.iter().position(|(t, _)| t.id == id) {
            let left = self.parked[i].0.downloads.saturating_sub(1);
            self.parked[i].0.downloads = left;
            if left == 0 {
                self.parked.remove(i);
            }
        }
    }

    /// Pause, Resume or Cancel of a running download (Windows, see dlctl). False: it could not be done.
    fn control_download(&mut self, action: &str, v: &Value) -> bool {
        let op = v["op"].as_u64().unwrap_or(0);
        let Some(i) = self.state.downloads.iter().position(|d| op > 0 && d.op == op && d.status == "downloading")
        else {
            return true; // it has ended meanwhile
        };
        match action {
            "pause" if dlctl::pause(op) || video::pause(op) => self.state.downloads[i].paused = true,
            "resume" if dlctl::resume(op) || video::resume(op) => self.state.downloads[i].paused = false,
            "cancel" => {
                if let Some(tab) = dlctl::cancel(op).or_else(|| video::cancel(op)) {
                    self.state.downloads.remove(i);
                    self.tab_download_ended(tab);
                    self.state.save();
                }
            }
            _ => return false,
        }
        self.push_all_pages();
        self.push_chrome();
        self.refresh_bubble();
        true
    }

    /// A paused download that leaves the list is cancelled: nothing could resume it any more.
    fn drop_paused(&mut self, i: usize) {
        let d = &self.state.downloads[i];
        if d.paused {
            if let Some(tab) = dlctl::cancel(d.op).or_else(|| video::cancel(d.op)) {
                self.tab_download_ended(tab);
            }
        }
    }

    /// Windows: the person answered the "Save As" window of a download that was waiting.
    fn save_answer(&mut self, op: u64, tab: u32, chosen: Option<String>) {
        if dlctl::answer(op, chosen.as_deref()) {
            if let Some(path) = chosen {
                let file = std::path::Path::new(&path);
                let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("download").to_string();
                let folder = file.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                self.add_download(tab, name, folder);
                // its number, so that it can be paused and cancelled
                if let Some(d) = self.state.downloads.first_mut() {
                    d.op = op;
                }
                self.push_all_pages();
                self.refresh_bubble();
            }
        }
        // the count taken while it waited
        self.tab_download_ended(tab);
    }

    /// A download began: it goes on top of the list.
    fn add_download(&mut self, from: u32, name: String, folder: String) {
        self.state.downloads.insert(
            0,
            DownloadItem {
                name,
                time: now_human(),
                folder,
                status: "downloading".into(),
                removed: false,
                phone_id: 0,
                op: 0,
                paused: false,
            },
        );
        self.state.downloads.truncate(500);
        self.state.save();
        self.push_all_pages();
        // a link that turns out to be a file leaves the page where it was: nothing is loading any more
        self.set_loading(from, false);
        self.tab_download_started(from);
        self.dl_seq += 1;
        self.dl_unseen = false;
        self.push_chrome();
        self.refresh_bubble();
    }

    /// The Download button on a video (ui/video.js). The message can come from any script of the page, so it only
    /// ever leads to a video file being saved (see video.rs), and only for the tab that is being looked at.
    fn on_web_video(&mut self, tab: u32, uri: &str, body: &str) {
        if tab != self.active || self.video_asked.is_some_and(|t| t.elapsed().as_millis() < 1000) {
            return;
        }
        let Some(wanted) = body.strip_prefix(videolink::PREFIX).and_then(videolink::parse) else { return };
        let Some(t) = self.tabs.iter().find(|t| t.id == tab) else { return };
        let Some(origin) = passwords::site_origin(uri) else { return };
        if passwords::site_origin(&t.url).as_deref() != Some(origin.as_str()) {
            return;
        }
        self.video_asked = Some(Instant::now());
        // the cookies the web view would send there, for videos that need the person to be signed in
        let cookie = t
            .view
            .cookies_for_url(wanted.url.as_str())
            .map(|all| all.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "))
            .unwrap_or_default();
        let p = self.proxy.clone();
        let tell = move |note| {
            let _ = p.send_event(UserEvent::Video(note));
        };
        if !video::start(tab, wanted, cookie, tell) {
            self.video_say(tab, "failed");
        }
    }

    /// Shows "started" or "failed" on the page itself (the browser's own notes only appear on its own pages).
    fn video_say(&self, tab: u32, what: &str) {
        if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
            let _ = t.view.evaluate_script(&format!("window.__rmVideoSay&&window.__rmVideoSay('{what}')"));
        }
    }

    fn on_video(&mut self, note: video::Note) {
        match note {
            video::Note::Found(tab, op, name, answer) => {
                let (dir, ask) = {
                    let g = self.dl_prefs.lock().unwrap_or_else(|e| e.into_inner());
                    (g.dir.clone(), g.ask)
                };
                let folder = download_folder(&dir);
                let target = video::place(&folder, &name);
                if ask {
                    let p = self.proxy.clone();
                    std::thread::spawn(move || match dialogs::pick_save(&folder, &name) {
                        Ok(chosen) => match chosen {
                            Some(chosen) => {
                                let _ = p.send_event(UserEvent::Video(video::Note::Placed(tab, op, chosen, answer)));
                            }
                            None => {
                                let _ = answer.send(None);
                            }
                        },
                        Err(_) => {
                            let _ = p.send_event(UserEvent::Video(video::Note::Placed(tab, op, target, answer)));
                        }
                    });
                } else {
                    self.video_placed(tab, op, target, answer);
                }
            }
            video::Note::Placed(tab, op, target, answer) => self.video_placed(tab, op, target, answer),
            video::Note::Refused(tab, why) => self.video_say(
                tab,
                match why {
                    hls::Why::Protected => "protected",
                    hls::Why::Live => "live",
                    hls::Why::SeparateSound => "streamed",
                    hls::Why::Failed => "failed",
                },
            ),
            video::Note::Done(tab, op, path, ok) => {
                if !ok {
                    self.video_say(tab, "failed");
                }
                let path = path.to_string_lossy().to_string();
                let _ = self.proxy.send_event(UserEvent::DownloadDone(tab, Some(op), Some(path), ok));
            }
        }
    }

    /// A video's file name is settled: the download starts.
    fn video_placed(&mut self, tab: u32, op: u64, target: PathBuf, answer: std::sync::mpsc::Sender<Option<PathBuf>>) {
        let file = target.file_name().and_then(|n| n.to_str()).unwrap_or("video").to_string();
        let saved_in = target.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        self.add_download(tab, file, saved_in);
        // its number, so that it can be paused and cancelled
        if let Some(d) = self.state.downloads.first_mut() {
            d.op = op;
        }
        self.push_all_pages();
        self.refresh_bubble();
        let _ = answer.send(Some(target));
        self.video_say(tab, "started");
    }

    /// The place of the downloads-list entry a page means: it names the entry by name, folder and time.
    fn find_download(&self, v: &Value) -> Option<usize> {
        let s = |k: &str| v[k].as_str().unwrap_or("");
        self.state.downloads.iter().position(|d| d.name == s("name") && d.folder == s("folder") && d.time == s("time"))
    }

    /// The sign-in is over (done, failed or cancelled): close its tab and go back to the page that started it.
    fn finish_sign_in(&mut self, page: u32) {
        let Some(t) = self.signin_tab.take() else { return };
        if !self.tabs.iter().any(|x| x.id == t) {
            return; // the person closed it already
        }
        let was_showing = self.active == t;
        self.close_tab(t);
        if was_showing && self.tabs.iter().any(|x| x.id == page) {
            self.select(page);
        }
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active)
    }

    fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// Opens a browser page (settings, history ...) in the current tab if it is blank, else a new tab.
    fn settings_at(&mut self, id: u32, hash: &str) {
        let plain = hash.is_empty()
            || (hash.starts_with('#') && hash.len() < 300 && hash.chars().all(|c| c.is_ascii_graphic()));
        let base = internal("settings");
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else { return };
        // a tab that has left Settings since keeps the address it has now
        if !plain || t.url.split('#').next() != Some(base.as_str()) {
            return;
        }
        let url = format!("{base}{hash}");
        if t.url != url {
            t.url = url;
            self.push_chrome();
        }
    }

    fn open_internal(&mut self, page: &str) {
        let url = internal(page);
        // Settings is open once, as in Chrome: its tab comes to the front, at the section that was asked for
        let settings = |u: &str| {
            let at = u.split('#').next();
            at == Some(internal("settings").as_str()) || at == Some(internal("extensions").as_str())
        };
        if settings(&url) {
            if let Some(id) = self.tabs.iter().find(|t| settings(&t.url)).map(|t| t.id) {
                self.select(id);
                // plain "Settings" leaves the tab where the person was in it
                if page != "settings" {
                    if let Some(t) = self.active_tab_mut() {
                        t.url = url.clone();
                        let _ = t.view.load_url(&url);
                    }
                    self.push_chrome();
                }
                return;
            }
        }
        let blank = self.active_tab().map(|t| t.url == internal("newtab")).unwrap_or(false);
        if blank {
            if let Some(t) = self.active_tab_mut() {
                t.url = url.clone();
                let _ = t.view.load_url(&url);
            }
            self.push_chrome();
        } else {
            self.new_tab_with(url, false);
        }
    }

    /// Opens a PDF file of this computer in a new tab: in the editor, or as the web view shows it when the editor
    /// is switched off.
    fn open_pdf(&mut self, path: &std::path::Path) {
        if self.state.settings.pdf_editor {
            self.new_tab_with(pdf_address(path), false);
        } else if let Ok(u) = url::Url::from_file_path(path) {
            self.new_tab_with(u.into(), false);
        }
    }

    /// Files and addresses the system handed over while the browser runs (macOS).
    pub fn open_files(&mut self, list: impl Iterator<Item = String>) {
        for item in list.take(10) {
            if let Some(path) = launch::pdf_file(&item) {
                self.open_pdf(&path);
            } else if let Some(u) = launch::from_args(std::iter::once(item)) {
                self.new_tab_with(u, false);
            }
        }
    }

    fn pdf_page(&mut self, id: u32, msg: &str) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        if !crate::textutil::is_on_origin(&self.tabs[i].url, pdf_origin()) {
            return;
        }
        let msg = msg.strip_prefix(PDF_PREFIX).unwrap_or_default();
        if msg == "open" {
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let _ = proxy.send_event(UserEvent::PdfChosen(id, dialogs::pick_pdf()));
            });
        } else if msg == "forget" {
            // the editor now shows a file that was dropped on it: there is no path to show or to write
            self.tabs[i].url = internal("pdf");
            self.push_chrome();
        } else if let Some((token, data)) = msg.strip_prefix("save:").and_then(|m| m.split_once(':')) {
            // only the file this very tab has open
            if pdffile::token_of(&self.tabs[i].url).as_deref() != Some(token) {
                return self.pdf_tell(id, "saved('failed')");
            }
            let (proxy, token, data) = (self.proxy.clone(), token.to_string(), data.to_string());
            std::thread::spawn(move || {
                use base64::Engine;
                let how = match base64::engine::general_purpose::STANDARD.decode(data.as_bytes()) {
                    Ok(bytes) => match pdffile::save(&token, &bytes) {
                        Ok(()) => "ok",
                        Err(pdffile::SaveError::Changed) => "changed",
                        Err(pdffile::SaveError::Failed) => "failed",
                    },
                    Err(_) => "failed",
                };
                let _ = proxy.send_event(UserEvent::PdfSaved(id, how));
            });
        }
    }

    /// Calls a function of the PDF editor's page.
    fn pdf_tell(&self, id: u32, call: &str) {
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            let _ = t.view.evaluate_script(&only_at(pdf_origin(), &format!("window.__rmPdf&&window.__rmPdf.{call}")));
        }
    }

    fn resolve(&self, text: &str) -> Option<String> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        // the path of a PDF file (what the address bar shows for one) opens it, and is never searched for
        let typed = suggest::unquoted(t);
        if typed.starts_with("file:") || std::path::Path::new(typed).is_absolute() {
            if let Some(path) = launch::pdf_file(typed) {
                return Some(if self.state.settings.pdf_editor {
                    pdf_address(&path)
                } else {
                    url::Url::from_file_path(&path).ok()?.into()
                });
            }
        }
        if let Some(p) = t.strip_prefix("about:") {
            return Some(internal(p));
        }
        if let Some(rest) = t.strip_prefix("http://") {
            let local = rest.starts_with("localhost") || rest.starts_with("127.0.0.1");
            if self.state.settings.https_only && !local {
                return Some(format!("https://{rest}"));
            }
            return Some(t.to_string());
        }
        if t.starts_with("https://") {
            return Some(t.to_string());
        }
        if !t.contains(' ') && t.contains('.') && !t.ends_with('.') {
            return Some(format!("https://{t}"));
        }
        Some(self.search_url(t))
    }

    /// The page of the search engine (Settings, Search) for these words.
    fn search_url(&self, words: &str) -> String {
        let q: String = url::form_urlencoded::byte_serialize(words.trim().as_bytes()).collect();
        let base = match self.state.settings.engine.as_str() {
            "Bing" => "https://www.bing.com/search?q=",
            "Ecosia" => "https://www.ecosia.org/search?q=",
            "DuckDuckGo" => "https://duckduckgo.com/?q=",
            _ => "https://www.google.com/search?q=",
        };
        format!("{base}{q}")
    }

    fn navigate(&mut self, text: &str) {
        if let Some(url) = self.resolve(text) {
            let id = self.active;
            // not every system says "started" before the answer comes, so the address bar says it itself
            let web = !is_internal(&url);
            self.load_in(id, url);
            self.set_loading(id, web);
            self.push_chrome();
        }
    }

    // ------------------------------------------------------------ pushing data to web views

    fn push_chrome(&self) {
        // "Bookmarks bar only on the new tab page": the bar appears and disappears as the page changes.
        if self.state.settings.bookmarks_bar == "newtab" {
            self.layout();
        }
        let st = &self.state.settings;
        let mut tabs = self.tabs_json();
        let icons = new_icons(&mut tabs, &mut self.sent_icons.borrow_mut());
        let active = self.active_tab();
        let starred = active.map(|t| self.state.bookmarks.iter().any(|b| b.url == t.url)).unwrap_or(false);
        let v = json!({
            "tabs": tabs,
            "icons": icons,
            "starred": starred,
            "badCert": active.map(|t| permissions::bad_certificate(&t.url)).unwrap_or(false),
            "internal": active.map(|t| is_internal(&t.url)).unwrap_or(true),
            "sync": self.state.backup.provider.is_some(),
            "bookmarks": self.state.bookmarks,
            "showBar": bm_height(st, self.on_newtab()) > 0.0,
            "vertical": st.vertical_tabs,
            "frameless": self.frameless(),
            "maximized": self.window.is_maximized(),
            "home": st.show_home,
            "uiLang": st.ui_language,
            "syncBtn": st.show_sync_button,
            "tabSearch": st.show_tab_search,
            "hover": st.hover_cards && !st.vertical_tabs,
            "engine": st.engine,
            "theme": st.theme,
            "update": matches!(self.update, Status::Ready { .. }),
            "dl": {
                "seq": self.dl_seq,
                "busy": self.dl_seq > 0 && self.state.downloads.iter().any(|d| d.status == "downloading"),
                "unseen": self.dl_unseen,
            },
            "blocked": active.map(|t| t.blocked).unwrap_or(0),
        });
        if let Ok(mut lang) = UI_LANG.lock() {
            lang.clone_from(&st.ui_language);
        }
        if let Ok(mut theme) = UI_THEME.lock() {
            theme.clone_from(&st.theme);
        }
        let _ = self.chrome.evaluate_script(&format!(
            "window.__state({v});window.__rmLang&&window.__rmLang({})",
            json!(st.ui_language)
        ));
    }

    fn send_page(&self, id: u32, v: Value) {
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            let _ = t.view.evaluate_script(&only_at(origin(), &format!("window.__recv&&window.__recv({v})")));
        }
    }

    fn toast(&self, id: u32, msg: &str) {
        self.send_page(id, json!({ "type": "toast", "msg": msg }));
    }

    /// The state the pages see.
    fn state_json(&self) -> Value {
        let mut v = serde_json::to_value(&self.state).unwrap_or(Value::Null);
        // Languages: only Windows can tell websites the list (after a restart); the others send the system's languages.
        v["lang"] = json!({
            "header": cfg!(target_os = "windows"),
            "restart": cfg!(target_os = "windows")
                && translate::browser_args(&self.state.settings.languages) != self.lang_boot,
            "sent": translate::accept_header(&self.state.settings.languages),
        });
        // The folder downloads go to right now (the system one, or the one chosen with "Change").
        v["download_path"] = json!(download_folder(&self.state.settings.download_dir).to_string_lossy());
        v["default_browser"] = json!({
            "status": self.default_status.map(|s| s.word()).unwrap_or("unchecked"),
            "checking": self.default_checking,
            "msg": self.default_msg,
        });
        // What the lists of passwords and addresses show. A saved password itself is never in here: the page asks
        // for one when the person presses "Show" or "Copy" (see "pwReveal").
        let empty = self.vault.is_none() && !vault::exists();
        let (logins, never, addresses) = match &self.vault {
            Some(vt) => (
                vt.data
                    .logins
                    .iter()
                    .map(|l| {
                        json!({ "id": l.id, "origin": l.origin, "host": passwords::host_label(&l.origin), "username": l.username, "time": l.time })
                    })
                    .collect::<Vec<_>>(),
                vt.data.never.clone(),
                vt.data.addresses.iter().map(|a| serde_json::to_value(a).unwrap_or(Value::Null)).collect::<Vec<_>>(),
            ),
            None => (vec![], vec![], vec![]),
        };
        v["pw"] = json!({
            "ready": self.vault.is_some() || empty,
            "err": self.vault_err,
            "logins": logins,
            "never": never,
            "addresses": addresses,
        });
        v
    }

    fn push_state(&self, id: u32) {
        self.send_page(
            id,
            json!({ "type": "state", "state": self.state_json(), "os": std::env::consts::OS, "update": self.update_json() }),
        );
    }

    fn push_all_pages(&self) {
        self.sync_dl_prefs();
        for t in &self.tabs {
            if is_internal(&t.url) {
                self.push_state(t.id);
            }
        }
    }

    // ------------------------------------------------------------ events

    pub fn on_event(&mut self, ev: UserEvent) {
        self.handle_event(ev);
        self.mark_menu();
    }

    /// Tells the toolbar when the ⋮ menu has opened or closed.
    fn mark_menu(&mut self) {
        let open = self.menu.is_some() && self.menu_kind == MenuKind::Main;
        if open != self.menu_shown {
            self.menu_shown = open;
            self.run_chrome(&format!("window.__menu&&window.__menu({open})"));
        }
    }

    fn handle_event(&mut self, ev: UserEvent) {
        match ev {
            UserEvent::Ipc { from, msg } => {
                self.touch();
                if let Ok(v) = serde_json::from_str::<Value>(&msg) {
                    match from {
                        Source::Chrome => self.on_chrome(&v),
                        Source::Menu => self.on_menu(&v),
                        Source::Page(id) => self.on_page(id, &v),
                    }
                }
            }
            UserEvent::WebPw(tab, uri, body) => {
                self.touch();
                self.on_web_pw(tab, &uri, &body);
            }
            UserEvent::WebTr(tab, uri, body) => {
                self.on_web_tr(tab, &uri, &body);
            }
            UserEvent::SiteAnswer(site, perms, allow) => {
                for p in perms {
                    sites::set_choice(&mut self.state.settings, &site, p, if allow { 1 } else { 2 });
                }
                self.state.save();
                self.push_all_pages();
            }
            UserEvent::NotificationAsk(question, tab, site) => self.show_note(question, tab, site),
            UserEvent::Loading(id, on) => {
                // the page that asked about notifications is being left
                if on && self.note.as_ref().is_some_and(|n| n.tab == Some(id)) {
                    self.answer_note(None);
                }
                self.set_loading(id, on);
                if !on {
                    self.fill_source(id);
                }
                // a picture of the new page for its card, once it has had time to be drawn
                if !on && id == self.active {
                    let p = self.proxy.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(1200));
                        let _ = p.send_event(UserEvent::Snap(id));
                    });
                }
            }
            UserEvent::Source(id, save, answer) => self.on_source(id, save, answer),
            UserEvent::Snap(id) => {
                if id == self.active {
                    self.snap();
                }
            }
            UserEvent::Thumb(id, site, picture) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.thumb = picture;
                    t.thumb_site = site;
                }
            }
            UserEvent::Url(id, url) => {
                if self.note.as_ref().is_some_and(|n| n.tab == Some(id) && n.page != sites::site_of(&url)) {
                    self.answer_note(None);
                }
                let mut record = None;
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    if t.url != url {
                        t.blocked = 0;
                    }
                    t.url = url.clone();
                    if url.starts_with("http") && !is_internal(&url) {
                        t.web = url.clone();
                    }
                    if !t.private && url.starts_with("http") && !is_internal(&url) {
                        record = Some(url.clone());
                    }
                }
                if self.tabs.iter().any(|t| t.id == id && t.pinned) {
                    self.save_pins();
                }
                // The list of suggestions belongs to one page: it goes when that tab loads another one.
                if self.menu_kind == MenuKind::Fill
                    && self.menu.is_some()
                    && self.fill_ctx.as_ref().map(|c| c.tab == id).unwrap_or(false)
                {
                    self.menu = None;
                    self.fill_ctx = None;
                }
                if let Some(u) = record {
                    let host = url::Url::parse(&u)
                        .ok()
                        .and_then(|x| x.host_str().map(String::from))
                        .unwrap_or_else(|| u.clone());
                    self.state.push_history(&u, &host);
                    self.state.save();
                }
                self.push_chrome();
            }
            UserEvent::Title(id, title) => {
                let mut url = None;
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.title = title.clone();
                    if !t.private {
                        url = Some(t.url.clone());
                    }
                }
                if let (Some(u), Some(h)) = (url, self.state.history.first_mut()) {
                    if h.url == u {
                        h.title = title;
                    }
                }
                self.push_chrome();
            }
            UserEvent::PopupBlocked(id) => {
                self.set_loading(id, false);
                // a tab that was opened only for the ad goes again
                if self.tabs.iter().any(|t| t.id == id && !t.shown && t.opener.is_some()) {
                    self.park_tab(id);
                }
            }
            UserEvent::PdfPage(id, msg) => self.pdf_page(id, &msg),
            UserEvent::PdfChosen(id, chosen) => match chosen {
                Ok(Some(path)) if launch::pdf_file(&path.to_string_lossy()).is_some() => {
                    self.load_in(id, pdf_address(&path));
                    self.push_chrome();
                }
                Ok(_) => {}
                Err(_) => self.pdf_tell(id, "noDialog()"),
            },
            UserEvent::PdfSaved(id, how) => self.pdf_tell(id, &format!("saved('{how}')")),
            UserEvent::OpenTab(from, u) => {
                let page = self.tabs.iter().find(|t| t.id == from).map(|t| t.url.clone()).unwrap_or_default();
                // an ad asking for a tab of its own gets none
                if adblock::blocked_popup(&u, &page) {
                    return;
                }
                self.popup_from = Some(page);
                // a page in a private tab opens private tabs
                let private = self.tabs.iter().any(|t| t.id == from && t.private);
                let id = self.new_tab_with(u, private);
                self.popup_from = None;
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.opener = Some(from);
                }
            }
            UserEvent::Shown(id) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.shown = true;
                }
            }
            UserEvent::PageClose(id) => {
                if self.tabs.iter().any(|t| t.id == id && t.opener.is_some()) {
                    self.park_tab(id);
                }
            }
            UserEvent::DownloadCancelled(id) => {
                self.set_loading(id, false);
                if self.tabs.iter().any(|t| t.id == id && t.opener.is_some() && !t.shown) {
                    self.park_tab(id);
                }
            }
            UserEvent::SignInTab(u) => {
                let id = self.new_tab_with(u, false);
                self.signin_tab = Some(id);
            }
            UserEvent::Download(from, name, folder) => self.add_download(from, name, folder),
            // counted as a download of the tab already now: a tab opened only for it leaves the row at once
            UserEvent::SaveAsk(_, tab) => {
                self.set_loading(tab, false);
                self.tab_download_started(tab);
            }
            UserEvent::SaveAnswer(op, tab, chosen) => self.save_answer(op, tab, chosen),
            UserEvent::WebVideo(tab, uri, body) => {
                self.touch();
                self.on_web_video(tab, &uri, &body);
            }
            UserEvent::Video(note) => self.on_video(note),
            UserEvent::AskText(kind, answer) => self.ask_copy(kind, &answer),
            UserEvent::SelectMenu(tab, uri, body) => self.on_select_menu(tab, &uri, &body),
            UserEvent::Selection(tab, answer) => self.on_selection(tab, answer),
            UserEvent::Icon(tab, uri, body) => self.on_icon(tab, &uri, body),
            UserEvent::IconReady(tab, asked, icon) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab && t.icon_asked == asked) {
                    t.icon = icon.clone();
                    if self.icons.len() >= 60 {
                        self.icons.clear();
                    }
                    self.icons.insert(asked, icon);
                    self.push_chrome();
                }
            }
            UserEvent::DownloadControl(op, path) => {
                let p = std::path::Path::new(&path);
                if let (Some(dir), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) {
                    let dir = dir.to_string_lossy();
                    // the newest entry for this file that has no number yet
                    if let Some(d) = self.state.downloads.iter_mut().find(|d| {
                        d.status == "downloading" && d.op == 0 && d.name == name && files::same_folder(&d.folder, &dir)
                    }) {
                        d.op = op;
                        self.push_all_pages();
                        self.refresh_bubble();
                    }
                }
            }
            UserEvent::DownloadDone(from, op, path, ok) => {
                self.tab_download_ended(from);
                // Which entry ended? The one with this file's name and folder, else the oldest one still running.
                let by_path = path.as_deref().and_then(|p| {
                    let p = std::path::Path::new(p);
                    let (dir, name) = (p.parent()?.to_string_lossy().to_string(), p.file_name()?.to_str()?.to_string());
                    self.state.downloads.iter().position(|d| {
                        d.status == "downloading" && d.name == name && files::same_folder(&d.folder, &dir)
                    })
                });
                let idx = match op {
                    // the number says which one it is (and says nothing about another if that entry is gone)
                    Some(op) => self.state.downloads.iter().position(|d| d.op == op),
                    None => by_path.or_else(|| self.state.downloads.iter().rposition(|d| d.status == "downloading")),
                };
                if let Some(i) = idx {
                    let status = if ok { "done" } else { "failed" };
                    self.state.downloads[i].status = status.to_string();
                    self.state.downloads[i].op = 0;
                    self.state.downloads[i].paused = false;
                    self.state.save();
                }
                // "Show downloads when they're done": the Downloads page opens in a tab in the background.
                let shown = self.tabs.iter().any(|t| t.url.starts_with(&internal("downloads")));
                if ok && self.state.settings.show_downloads_done && !shown {
                    self.new_background_tab(internal("downloads"));
                }
                self.push_all_pages();
                self.dl_unseen = !(self.menu.is_some() && self.menu_kind == MenuKind::Downloads);
                self.push_chrome();
                self.refresh_bubble();
            }
            UserEvent::CloseMenu => self.dismiss_menu(),
            UserEvent::Suggest(seq, typed, list) => self.on_suggest(seq, &typed, list),
            UserEvent::TabKey(id, back) => {
                if id == self.active {
                    self.cycle_tab(back);
                }
            }
            UserEvent::TabCommand(id, body) => {
                if id == self.active {
                    if let Ok(v) = serde_json::from_str::<Value>(&body) {
                        self.tab_key(&v);
                    }
                }
            }
            UserEvent::Blocked(id, n) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.blocked = n;
                }
                if id == self.active {
                    self.run_chrome(&format!("window.__blocked&&window.__blocked({n})"));
                }
            }
            UserEvent::Cloud(m) => self.on_cloud(m),
            UserEvent::Update(m) => self.on_update(m),
            UserEvent::Tick => {
                self.parked.retain(|(t, since)| t.downloads > 0 || since.elapsed() < Duration::from_secs(60));
                self.on_tick();
            }
        }
        // add-on switches were changed and their panel has closed: the page in front is made again with them
        if self.addons_dirty && !(self.menu.is_some() && self.menu_kind == MenuKind::Addons) {
            self.addons_dirty = false;
            let id = self.active;
            if self.stale(id) && self.active_tab().map(|t| !is_internal(&t.url)).unwrap_or(false) {
                self.rebuild_tab(id, None);
                self.layout();
                self.push_chrome();
            }
        }
    }

    fn run_js(&self, js: &str) {
        if let Some(t) = self.active_tab() {
            let _ = t.view.evaluate_script(js);
        }
    }

    // ------------------------------------------------------------ the list under the address bar

    fn run_chrome(&self, js: &str) {
        let _ = self.chrome.evaluate_script(js);
    }

    fn omni_open(&self) -> bool {
        self.menu.is_some() && self.menu_kind == MenuKind::Omni
    }

    /// Closes the list and drops engine answers that are still on the way.
    fn omni_close(&mut self) {
        self.omni.seq.fetch_add(1, Ordering::SeqCst);
        if self.omni_open() {
            self.menu = None;
        }
    }

    fn omni_json(&self) -> Value {
        let rows: Vec<Value> = self
            .omni
            .rows
            .iter()
            .map(|r| json!({ "kind": r.kind, "text": r.text, "title": r.title, "bookmark": r.bookmark }))
            .collect();
        json!({ "rows": rows, "sel": self.omni.sel, "typed": self.omni.typed, "engine": self.state.settings.engine })
    }

    /// Sends what the list shows to its view (it asks for this itself once it has loaded).
    fn omni_push(&self) {
        if let (true, Some(m)) = (self.omni_open(), &self.menu) {
            let _ = m.evaluate_script(&format!("window.__omni&&window.__omni({})", self.omni_json()));
        }
    }

    /// Builds the lines for the typed text from the history, the bookmarks and what the engine suggested.
    fn omni_rebuild(&mut self) {
        let st = &self.state;
        let built = if self.omni.typed.trim().is_empty() {
            suggest::recent(st.history.iter().map(|h| h.url.as_str()))
        } else {
            let pages = suggest::pages(
                st.bookmarks.iter().map(|b| (b.title.as_str(), b.url.as_str())),
                st.history.iter().map(|h| (h.title.as_str(), h.url.as_str())),
            );
            suggest::build(&self.omni.typed, &pages, &self.omni.net, self.omni.inline_ok)
        };
        self.omni.rows = built.rows;
        self.omni.inline = built.inline;
    }

    /// Opens the list, or updates it when it is open; closes it when there is nothing to list.
    fn omni_show(&mut self) {
        if self.omni.rows.is_empty() {
            self.omni_close();
            return;
        }
        if self.menu.is_some() {
            if self.omni_open() {
                if let Some(m) = &self.menu {
                    let _ = m.set_bounds(self.menu_rect());
                }
                self.omni_push();
            }
            return;
        }
        self.menu_kind = MenuKind::Omni;
        let url = format!("{}#theme={}", internal("omnibox"), self.state.settings.theme);
        let init = format!("window.__OMNI={};", self.omni_json());
        let p = self.proxy.clone();
        // Like the list of saved logins, it does not take the keyboard: the person keeps typing in the address bar.
        let builder = with_lang_args(WebViewBuilder::new())
            .with_bounds(self.menu_rect())
            .with_focused(false)
            .with_url(url)
            .with_custom_protocol("app".into(), |_, req| serve(&req))
            .with_ipc_handler(move |req: Request<String>| {
                if is_internal(&req.uri().to_string()) {
                    let _ = p.send_event(UserEvent::Ipc { from: Source::Menu, msg: req.into_body() });
                }
            })
            .with_initialization_script(init.as_str());
        self.menu = Some(attach(builder, &self.window, &self.surface));
    }

    /// Where the address field is, as the toolbar reports it with every message about the list.
    fn omni_place(&mut self, v: &Value) {
        let n = |k: &str| v[k].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0);
        let (x, y, w) = (n("x").max(0.0), n("y").max(0.0), n("w"));
        if w >= 120.0 {
            // a little gap under the field
            self.omni.at = (x, y + 2.0, w);
        }
    }

    /// Something was typed in the address bar (or it was clicked while empty): list what matches.
    fn on_omni(&mut self, v: &Value) {
        if self.menu.is_some() && !self.omni_open() {
            return; // the menu or another box is open
        }
        let text = v["text"].as_str().unwrap_or("").to_string();
        if text.len() > 4096 {
            self.omni_close();
            return;
        }
        self.omni_place(v);
        if self.omni.at.2 < 120.0 {
            return; // the toolbar has not said where its field is
        }
        let typing_forward = v["end"].as_bool() == Some(true) && v["del"].as_bool() != Some(true);
        self.omni.inline_ok = typing_forward;
        let lower = text.trim().to_lowercase();
        // Suggestions of the engine for the text a moment ago stay while they still fit it.
        self.omni.net.retain(|s| !lower.is_empty() && s.to_lowercase().starts_with(&lower));
        self.omni.typed = text.clone();
        self.omni_rebuild();
        self.omni.sel = if text.trim().is_empty() { None } else { Some(0) };
        self.omni_ask_engine();
        self.omni_show();
        if let (true, Some(full)) = (self.omni_open(), self.omni.inline.clone()) {
            self.run_chrome(&format!("window.__inline&&window.__inline({},{})", json!(text), json!(full)));
        }
    }

    /// Asks the search engine for suggestions for the typed text, after a short pause in the typing.
    fn omni_ask_engine(&mut self) {
        let seq = self.omni.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let typed = self.omni.typed.trim().to_string();
        let private = self.active_tab().map(|t| t.private).unwrap_or(false);
        if !suggest::wants_network(&typed, private, self.state.settings.suggest_search) {
            return;
        }
        let engine = self.state.settings.engine.clone();
        let latest = self.omni.seq.clone();
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            if latest.load(Ordering::SeqCst) != seq {
                return;
            }
            let list = suggest::fetch(suggest_get, &engine, &typed);
            if latest.load(Ordering::SeqCst) == seq && !list.is_empty() {
                let _ = p.send_event(UserEvent::Suggest(seq, typed, list));
            }
        });
    }

    /// The engine answered.
    fn on_suggest(&mut self, seq: u64, typed: &str, list: Vec<String>) {
        if !self.omni_open() || seq != self.omni.seq.load(Ordering::SeqCst) || typed != self.omni.typed.trim() {
            return;
        }
        let kept = self.omni.sel.filter(|&i| i > 0).and_then(|i| self.omni.rows.get(i)).map(|r| r.text.clone());
        self.omni.net = list;
        self.omni_rebuild();
        if let Some(t) = kept {
            self.omni.sel = self.omni.rows.iter().position(|r| r.text == t).or(Some(0));
        }
        self.omni_show();
    }

    /// The arrow keys: down and up go through the lines and put each one's text in the box. With the list closed they
    /// open it for the text that is in the box.
    fn omni_move(&mut self, v: &Value) {
        if !self.omni_open() {
            if self.menu.is_some() {
                return;
            }
            self.omni_place(v);
            if self.omni.at.2 < 120.0 {
                return;
            }
            self.omni.typed = v["text"].as_str().unwrap_or("").chars().take(4096).collect();
            self.omni.net.clear();
            self.omni.inline_ok = false;
            self.omni_rebuild();
            self.omni.sel = if self.omni.typed.trim().is_empty() { None } else { Some(0) };
            self.omni_ask_engine();
            self.omni_show();
            return;
        }
        let n = self.omni.rows.len();
        if n == 0 {
            return;
        }
        let blank = self.omni.typed.trim().is_empty();
        let down = v["dir"].as_i64().unwrap_or(1) >= 0;
        self.omni.sel = match (self.omni.sel, down) {
            (None, true) => Some(0),
            (None, false) => Some(n - 1),
            (Some(i), true) if i + 1 < n => Some(i + 1),
            (Some(_), true) => (!blank).then_some(0),
            (Some(0), false) => (!blank).then_some(n - 1),
            (Some(i), false) => Some(i - 1),
        };
        // The first line is the typed text (with its completion); no line is the typed text too.
        let (text, from) = match self.omni.sel {
            Some(i) if i > 0 || blank => (self.omni.rows[i].text.clone(), None),
            _ => match &self.omni.inline {
                Some(full) => (full.clone(), Some(self.omni.typed.encode_utf16().count())),
                None => (self.omni.typed.clone(), None),
            },
        };
        self.run_chrome(&format!("window.__omniText&&window.__omniText({},{})", json!(text), json!(from)));
        self.omni_push();
    }

    /// Esc: the first one closes the list and puts back what was typed; with no list it puts back the address of the page.
    fn omni_escape(&mut self) {
        let was = self.omni_open();
        let typed = was.then(|| self.omni.typed.clone());
        self.omni_close();
        self.run_chrome(&format!("window.__omniClosed&&window.__omniClosed({})", json!(typed)));
    }

    /// A line of the list was picked (with the mouse, or with the arrow keys and Enter).
    fn omni_open_row(&mut self, r: &suggest::Row) {
        if r.searches() {
            let url = self.search_url(&r.go);
            let id = self.active;
            self.load_in(id, url);
            self.push_chrome();
        } else {
            self.navigate(&r.go);
        }
    }

    fn go_in(&mut self, id: u32, text: &str) {
        if let Some(url) = self.resolve(text) {
            self.load_in(id, url);
            self.push_chrome();
        }
    }

    fn on_chrome(&mut self, v: &Value) {
        let id = v["id"].as_u64().unwrap_or(0) as u32;
        match v["cmd"].as_str().unwrap_or("") {
            "new" => {
                self.new_tab_with(internal("newtab"), false);
            }
            "newPrivate" => {
                self.new_tab_with(internal("newtab"), true);
            }
            "close" => self.close_tab(id),
            "select" => self.select(id),
            "moveTab" => self.move_tab(id, v["to"].as_u64().unwrap_or(0) as usize),
            "tabKey" => self.tab_key(v),
            "icons" => {
                self.sent_icons.borrow_mut().clear();
                self.push_chrome();
            }
            "tabMenu" => {
                if self.tabs.iter().any(|t| t.id == id) {
                    let at = |k: &str| v[k].as_f64().unwrap_or(0.0).max(0.0);
                    self.tab_menu = id;
                    self.sel_at = (at("x"), at("y"));
                    self.menu = None;
                    self.open_popup(MenuKind::TabMenu);
                }
            }
            "go" => {
                let text = v["text"].as_str().unwrap_or("").to_string();
                // After the arrow keys the box holds a line of the list: that line says whether it is a search or a site.
                let picked = if v["pick"].as_bool() == Some(true) && self.omni_open() {
                    self.omni.sel.and_then(|i| self.omni.rows.get(i)).filter(|r| r.text == text).cloned()
                } else {
                    None
                };
                if self.omni_open() {
                    self.omni_close();
                }
                match picked {
                    Some(r) => self.omni_open_row(&r),
                    None => self.navigate(&text),
                }
            }
            "omni" => self.on_omni(v),
            "omniMove" => self.omni_move(v),
            "omniEsc" => self.omni_escape(),
            "back" => self.run_js("history.back()"),
            "forward" => self.run_js("history.forward()"),
            "reload" => self.run_js("location.reload()"),
            "stop" => {
                self.run_js("window.stop()");
                let id = self.active;
                self.set_loading(id, false);
            }
            "downloads" => {
                self.dl_unseen = false;
                self.toggle_popup(MenuKind::Downloads);
                self.push_chrome();
            }
            "addons" => self.toggle_popup(MenuKind::Addons),
            "siteInfo" => {
                let Some((id, url)) = self.active_tab().map(|t| (t.id, t.url.clone())) else { return };
                let Some(site) = web_host(&url) else { return };
                if self.menu.is_none() {
                    self.site_x = v["x"].as_f64().unwrap_or(0.0).max(0.0);
                    self.site_h = SITE_H;
                    self.site_for = (id, site);
                }
                self.toggle_popup(MenuKind::Site);
            }
            "ask" => {
                self.dismiss_menu();
                self.toggle_ask();
            }
            "askClose" => {
                if self.ask.as_ref().is_some_and(|a| a.open) {
                    self.toggle_ask();
                }
            }
            "askNew" => {
                if let Some(a) = &self.ask {
                    let _ = a.chat.load_url(ask::URL);
                }
            }
            "askDo" => self.ask_do(v["kind"].as_str().unwrap_or("")),
            "askReady" => {
                if !self.ask_note.is_empty() {
                    let note = self.ask_note.clone();
                    self.ask_say(&note);
                }
            }
            "star" => self.toggle_star(),
            "translate" => {
                // The press that came just before this click already closed the box; do not open it again.
                let just_closed = self
                    .menu_closed
                    .map(|(t, k)| k == MenuKind::Translate && t.elapsed().as_millis() < 300)
                    .unwrap_or(false);
                if just_closed {
                } else if self.menu.is_some() {
                    self.menu = None;
                } else {
                    self.translate_active();
                }
            }
            "home" => self.go_home(),
            "sync" => self.open_internal("settings#backup"),
            "menu" => self.toggle_popup(MenuKind::Main),
            "tabSearch" => self.toggle_popup(MenuKind::Tabs),
            "nextTab" => self.cycle_tab(false),
            "prevTab" => self.cycle_tab(true),
            "snap" => self.snap(),
            "card" => self.show_card(id, v),
            "cardOff" => self.card = None,
            // A press in the address field keeps its list open; any other press in the toolbar closes whatever is open.
            "dismiss" => {
                if !(v["keep"].as_str() == Some("omni") && self.omni_open()) {
                    self.dismiss_menu();
                }
            }
            // The window buttons and the drag and resize areas, drawn by the toolbar view when there is no title bar.
            "winDrag" if self.frameless() => {
                let _ = self.window.drag_window();
            }
            "winMin" if self.frameless() => self.window.set_minimized(true),
            "winMax" if self.frameless() => self.window.set_maximized(!self.window.is_maximized()),
            "winClose" if self.frameless() => self.quit = true,
            "winResize" if self.frameless() && !self.window.is_maximized() => {
                let dir = match v["dir"].as_str().unwrap_or("") {
                    "North" => Some(ResizeDirection::North),
                    "South" => Some(ResizeDirection::South),
                    "East" => Some(ResizeDirection::East),
                    "West" => Some(ResizeDirection::West),
                    "NorthEast" => Some(ResizeDirection::NorthEast),
                    "NorthWest" => Some(ResizeDirection::NorthWest),
                    "SouthEast" => Some(ResizeDirection::SouthEast),
                    "SouthWest" => Some(ResizeDirection::SouthWest),
                    _ => None,
                };
                if let Some(d) = dir {
                    let _ = self.window.drag_resize_window(d);
                }
            }
            _ => {}
        }
    }

    /// The Home button: the new tab page, or the address chosen in Settings, Appearance.
    fn go_home(&mut self) {
        let home = self.state.settings.home_url.trim().to_string();
        if home.is_empty() {
            self.navigate("about:newtab");
        } else {
            self.navigate(&home);
        }
    }

    /// Ctrl+Tab: the next tab, or the one used just before this one (a setting).
    fn cycle_tab(&mut self, back: bool) {
        let n = self.tabs.len();
        if n < 2 {
            return;
        }
        let next = if self.state.settings.ctrl_tab_recent {
            self.recent.iter().copied().find(|&i| i != self.active && self.tabs.iter().any(|t| t.id == i))
        } else {
            let i = self.tabs.iter().position(|t| t.id == self.active).unwrap_or(0);
            Some(self.tabs[if back { (i + n - 1) % n } else { (i + 1) % n }].id)
        };
        if let Some(id) = next {
            self.select(id);
        }
    }

    fn apply_page_zoom(&mut self) {
        let z = self.state.settings.page_zoom as f64 / 100.0;
        for t in &mut self.tabs {
            t.zoom = z;
            let _ = t.view.zoom(z);
        }
    }

    fn toggle_star(&mut self) {
        let Some(t) = self.active_tab() else { return };
        if is_internal(&t.url) {
            return;
        }
        let url = t.url.clone();
        let title = if t.title.is_empty() { url.clone() } else { t.title.clone() };
        if let Some(i) = self.state.bookmarks.iter().position(|b| b.url == url) {
            self.state.bookmarks.remove(i);
        } else {
            self.state.bookmarks.push(crate::state::Bookmark { title, url });
        }
        self.state.save();
        self.push_chrome();
        self.push_all_pages();
    }

    fn zoom(&mut self, delta: f64) {
        let mut label = 100;
        if let Some(t) = self.active_tab_mut() {
            t.zoom = (t.zoom + delta).clamp(0.5, 2.0);
            let _ = t.view.zoom(t.zoom);
            label = (t.zoom * 100.0).round() as i32;
        }
        if let Some(m) = &self.menu {
            let _ = m.evaluate_script(&format!("window.__zoom({label})"));
        }
    }

    fn on_menu(&mut self, v: &Value) {
        match v["cmd"].as_str().unwrap_or("") {
            "closeMenu" => self.dismiss_menu(),
            "noteAnswer" => self.answer_note(v["allow"].as_bool()),
            "siteSize" if self.menu_kind == MenuKind::Site => {
                self.site_h = v["h"].as_f64().unwrap_or(SITE_H).clamp(120.0, 420.0);
                if let Some(m) = &self.menu {
                    let _ = m.set_bounds(self.menu_rect());
                }
            }
            "siteClear" if self.menu_kind == MenuKind::Site => {
                self.menu = None;
                self.clear_site_data();
            }
            "siteSettings" if self.menu_kind == MenuKind::Site => {
                self.menu = None;
                // only https pages (and pages of this computer) have permissions of their own
                let page = self.active_tab().and_then(|t| sites::site_of(&t.url));
                let page = page.map_or_else(|| "settings#sites".to_string(), |s| format!("settings#sites/site/{s}"));
                self.open_internal(&page);
            }
            "selDo" => self.sel_do(v["what"].as_str().unwrap_or("")),
            "tabDo" => self.tab_do(v["what"].as_str().unwrap_or("")),
            "qr" => {
                let Some((address, picture)) = self.qr.take() else { return };
                self.menu = None;
                if v["what"].as_str() == Some("save") {
                    let site = address.split('/').nth(2).unwrap_or("page");
                    let name = dialogs::safe_file_name(&format!("qrcode {site}.png"));
                    self.keep_file(&name, &picture);
                } else {
                    set_clipboard(&address);
                }
            }
            "dlOpen" => self.bubble_open(v),
            "dlPause" => {
                self.control_download("pause", v);
            }
            "dlResume" => {
                self.control_download("resume", v);
            }
            "dlCancel" => {
                self.control_download("cancel", v);
            }
            "dlShow" => {
                if let Some(d) = self.find_download(v).map(|i| self.state.downloads[i].clone()) {
                    match files::file_path(&d.folder, &d.name).filter(|p| !d.removed && p.exists()) {
                        Some(path) => {
                            if !files::reveal(&path) {
                                if let Some(dir) = path.parent() {
                                    let _ = open::that(dir);
                                }
                            }
                            self.menu = None;
                        }
                        None => self.download_gone(v),
                    }
                }
            }
            "dlAll" => {
                self.menu = None;
                self.open_internal("downloads");
            }
            "addonSet" => {
                let on = v["value"].as_bool() == Some(true);
                let st = &mut self.state.settings;
                match v["key"].as_str().unwrap_or("") {
                    "block_ads" => st.block_ads = on,
                    "block_trackers" => st.block_trackers = on,
                    "block_popups" => st.block_popups = on,
                    "hide_cookie_popups" => st.hide_cookie_popups = on,
                    "dark_pages" => st.dark_pages = on,
                    "claude_usage" => st.claude_usage = on,
                    _ => return,
                }
                self.bump_addons();
                self.addons_dirty = true;
                self.state.save();
                self.push_all_pages();
            }
            "addonSite" => {
                // the page is made again, which would cover the panel: it closes first
                self.menu = None;
                self.addons_dirty = false;
                self.toggle_site_addons();
            }
            "addonManage" => {
                self.menu = None;
                self.open_internal("extensions");
            }
            "omniReady" => self.omni_push(),
            "omniPick" => {
                let n = v["n"].as_u64().unwrap_or(u64::MAX) as usize;
                if let Some(r) = self.omni_open().then(|| self.omni.rows.get(n).cloned()).flatten() {
                    self.omni_close();
                    self.run_chrome("window.__omniDone&&window.__omniDone()");
                    self.omni_open_row(&r);
                }
            }
            "omniEsc" => self.omni_escape(),
            "pwFill" => self.do_fill(v["id"].as_u64().unwrap_or(0) as u32),
            "pwSave" => self.pw_save(),
            "pwNever" => self.pw_never(),
            "trGo" => self.tr_box_go(None),
            "trPick" => {
                let code = v["code"].as_str().unwrap_or("").to_string();
                self.tr_box_go(Some(code));
            }
            "trOrig" => {
                if let Some(tab) = self.pending_tr.as_ref().map(|p| p.tab) {
                    self.restore_translation(tab);
                }
            }
            "trAlways" => self.tr_box_list(true),
            "trNever" => self.tr_box_list(false),
            "trSettings" => {
                self.menu = None;
                self.pending_tr = None;
                self.open_internal("settings#languages");
            }
            "pwManage" => {
                let addr = v["kind"].as_str() == Some("addr");
                self.menu = None;
                self.fill_ctx = None;
                self.open_internal(if addr { "addresses" } else { "passwords" });
            }
            "selectTab" => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                self.menu = None;
                if self.tabs.iter().any(|t| t.id == id) {
                    self.select(id);
                }
            }
            "closeTab" => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                self.close_tab(id);
                if let Some(m) = &self.menu {
                    let _ = m.evaluate_script(&format!("window.__setTabs&&window.__setTabs({})", self.tabs_json()));
                }
            }
            "menuItem" => {
                let item = v["item"].as_str().unwrap_or("");
                if item == "zoomIn" || item == "zoomOut" {
                    self.zoom(if item == "zoomIn" { 0.1 } else { -0.1 });
                    return;
                }
                self.menu = None;
                match item {
                    "restartUpdate" => self.apply_update(),
                    "newTab" => {
                        self.new_tab_with(internal("newtab"), false);
                    }
                    "newPrivate" => {
                        self.new_tab_with(internal("newtab"), true);
                    }
                    "newWindow" => {
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = std::process::Command::new(exe).spawn();
                        }
                    }
                    "bookmarks" => self.open_internal("bookmarks"),
                    "history" => self.open_internal("history"),
                    "downloads" => self.open_internal("downloads"),
                    "pdf" => self.open_internal("pdf"),
                    "sync" => self.open_internal("settings#backup"),
                    "extensions" => self.open_internal("extensions"),
                    "siteAddons" => self.toggle_site_addons(),
                    "translatePage" => self.translate_active(),
                    "askClaude" => {
                        if !self.ask.as_ref().is_some_and(|a| a.open) {
                            self.toggle_ask();
                        }
                    }
                    "settings" => self.open_internal("settings"),
                    "help" => self.open_internal("settings#about"),
                    "print" => {
                        if let Some(t) = self.active_tab() {
                            let _ = t.view.print();
                        }
                    }
                    "exit" => {
                        self.state.save();
                        State::flush();
                        std::process::exit(0);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ the downloads and add-ons panels

    fn set_loading(&mut self, id: u32, on: bool) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            if t.loading.is_some() != on {
                t.loading = on.then(Instant::now);
                self.push_chrome();
            }
        }
    }

    fn bubble_json(&self, kind: MenuKind) -> Value {
        if kind == MenuKind::Site {
            let Some(t) = self.active_tab() else { return Value::Null };
            let state = if permissions::bad_certificate(&t.url) {
                "bad"
            } else if t.url.starts_with("https:") {
                "secure"
            } else {
                "insecure"
            };
            let cookies = t.view.cookies_for_url(&t.url).map(|all| all.len()).unwrap_or(0);
            return json!({ "kind": "site", "site": self.site_for.1, "state": state, "cookies": cookies });
        }
        if kind == MenuKind::Addons {
            let s = &self.state.settings;
            let site = self.site_of_active();
            let paused = site.as_deref().map(|h| self.paused_at(h).is_some()).unwrap_or(false);
            return json!({
                "kind": "addons",
                "on": {
                    "block_ads": s.block_ads, "block_trackers": s.block_trackers, "block_popups": s.block_popups,
                    "hide_cookie_popups": s.hide_cookie_popups, "dark_pages": s.dark_pages, "claude_usage": s.claude_usage,
                },
                "site": site, "paused": paused,
                "blocked": self.active_tab().map(|t| t.blocked).unwrap_or(0),
            });
        }
        let items: Vec<Value> = self
            .state
            .downloads
            .iter()
            .take(BUBBLE_DOWNLOADS)
            .map(|d| {
                json!({
                    "name": d.name, "folder": d.folder, "time": d.time, "status": d.status, "removed": d.removed,
                    "op": d.op, "paused": d.paused,
                    "risky": files::can_run(&d.name),
                })
            })
            .collect();
        json!({ "kind": "downloads", "items": items })
    }

    fn refresh_bubble(&self) {
        if self.menu_kind == MenuKind::Downloads {
            if let Some(m) = &self.menu {
                let _ = m.set_bounds(self.menu_rect());
                let _ = m.evaluate_script(&format!("window.__set&&window.__set({})", self.bubble_json(self.menu_kind)));
            }
        }
    }

    /// "Delete site data" of the site menu: the page's cookies and what it has stored, then the page loads again.
    fn clear_site_data(&mut self) {
        let (id, site) = self.site_for.clone();
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        // not another site that has taken the page's place since the menu was opened
        if web_host(&t.url).as_deref() != Some(site.as_str()) {
            return;
        }
        let root = url::Url::parse(&t.url).ok().and_then(|u| u.join("/").ok()).map(String::from);
        for address in std::iter::once(t.url.clone()).chain(root) {
            for cookie in t.view.cookies_for_url(&address).unwrap_or_default() {
                let _ = t.view.delete_cookie(&cookie);
            }
        }
        if let Some(origin) = passwords::site_origin(&t.url) {
            let _ = t.view.evaluate_script(&only_at(&origin, CLEAR_SITE_JS));
        }
    }

    /// "Open" in the downloads panel. A file that could run a program was asked about there first.
    fn bubble_open(&mut self, v: &Value) {
        let Some(i) = self.find_download(v) else { return };
        let d = self.state.downloads[i].clone();
        if d.status == "downloading" || d.status == "failed" || (files::can_run(&d.name) && v["run"] != true) {
            return;
        }
        match files::file_path(&d.folder, &d.name).filter(|p| !d.removed && p.is_file()) {
            Some(path) => {
                if open::that_detached(&path).is_ok() {
                    self.menu = None;
                }
            }
            None => self.download_gone(v),
        }
    }

    /// The file is not where it was saved any more: the lists say so.
    fn download_gone(&mut self, v: &Value) {
        if let Some(i) = self.find_download(v) {
            self.state.downloads[i].removed = true;
            self.state.save();
            self.push_all_pages();
            self.refresh_bubble();
        }
    }

    // ------------------------------------------------------------ commands from the browser's own pages

    fn provider(&self) -> Option<Provider> {
        self.state.backup.provider.as_deref().and_then(Provider::parse)
    }

    /// The saved passwords and addresses, locked for a backup. A backup that should hold them and cannot is not made
    /// at all, because it would take the place of the one that does.
    /// None: nothing is saved yet, so there is nothing to put in.
    fn sealed_secrets(&mut self) -> Result<Option<secrets::Sealed>, String> {
        let vt = self.vault()?;
        let lock = vt.data.backup_lock.as_ref().ok_or_else(|| secrets::NOT_SET.to_string())?;
        if !secrets::anything(&vt.data) {
            return Ok(None);
        }
        secrets::seal(lock, &vt.data).map(Some)
    }

    /// The person chose a backup password: passwords and autofill are part of backups from now on.
    fn set_backup_password(&mut self, password: &str) -> Result<(), String> {
        let lock = secrets::lock_from(password)?;
        let vt = self.vault()?;
        vt.data.backup_lock = Some(lock);
        vt.save()?;
        self.state.backup.items.passwords = true;
        self.state.save();
        Ok(())
    }

    /// Puts a downloaded backup back. `added` is how many saved passwords and addresses it brought (None: it had
    /// none, or the person left them out).
    fn apply_backup(&mut self, page: u32, payload: Payload, secrets_added: Option<(usize, usize)>) {
        let had_secrets = payload.secrets.is_some();
        let mut added = 0;
        if let Some(list) = payload.bookmarks {
            for b in list {
                if !self.state.bookmarks.iter().any(|x| x.url == b.url) {
                    self.state.bookmarks.push(b);
                    added += 1;
                }
            }
        }
        if let Some(items) = payload.history {
            for h in items {
                if !self.state.history.iter().any(|x| x.url == h.url) {
                    self.state.history.push(h);
                }
            }
            self.state.history.truncate(500);
        }
        if let Some(s) = payload.settings {
            // The download folder belongs to this computer (a path on another one means nothing here).
            let local = self.state.settings.clone();
            self.state.settings = s;
            self.state.settings.download_dir = local.download_dir;
            self.state.settings.migrate();
            self.bump_addons();
            self.apply_page_zoom();
            self.apply_frame();
        }
        if let Some(urls) = payload.tabs {
            for u in urls.into_iter().take(10) {
                self.new_tab_with(u, false);
            }
        }
        self.state.save();
        if self.tabs.iter().any(|t| t.id == page) {
            self.select(page);
        }
        self.layout();
        self.push_chrome();
        self.push_all_pages();
        let mut msg = json!({ "type": "restored", "from": payload.device_name, "added": added });
        if had_secrets {
            msg["secrets"] = match secrets_added {
                Some((logins, addresses)) => json!({ "logins": logins, "addresses": addresses }),
                None => json!({ "skipped": true }),
            };
        }
        self.send_page(page, msg);
    }

    /// The answer to "this backup holds passwords": the backup password, or leave them out.
    fn restore_secrets(&mut self, page: u32, password: &str, skip: bool) {
        let again = json!({ "type": "error", "msg": "Start the restore again." });
        let Some((asked_by, payload)) = self.pending_restore.take() else { return self.send_page(page, again) };
        if asked_by != page {
            self.pending_restore = Some((asked_by, payload));
            return self.send_page(page, again);
        }
        if skip {
            return self.apply_backup(page, payload, None);
        }
        let Some(sealed) = payload.secrets.as_ref() else { return self.apply_backup(page, payload, None) };
        let merged = secrets::open(password, sealed)
            .and_then(|s| self.vault().and_then(|vt| vt.merge(s.logins, s.never, s.addresses)));
        match merged {
            Ok(n) => self.apply_backup(page, payload, Some(n)),
            Err(e) => {
                // nothing has been restored yet: the person can try again or leave the passwords out
                self.pending_restore = Some((page, payload));
                self.send_page(page, json!({ "type": "restorePwError", "msg": e }));
            }
        }
    }

    fn make_payload(&mut self) -> Result<Payload, String> {
        let secrets = if self.state.backup.items.passwords { self.sealed_secrets()? } else { None };
        let it = &self.state.backup.items;
        let mut contents: Vec<String> = vec![];
        for (on, name) in [
            (it.bookmarks, "Bookmarks"),
            (it.history, "History"),
            (it.tabs, "Tabs"),
            (it.settings, "Settings"),
            (secrets.is_some(), "Passwords"),
        ] {
            if on {
                contents.push(name.to_string());
            }
        }
        let os = match std::env::consts::OS {
            "windows" => "Windows",
            "macos" => "macOS",
            "linux" => "Linux",
            other => other,
        };
        Ok(Payload {
            version: 1,
            device_id: self.state.device_id.clone(),
            device_name: self.state.device_name.clone(),
            os: os.to_string(),
            created: now_iso(),
            contents,
            bookmarks: it.bookmarks.then(|| self.state.bookmarks.clone()),
            history: it.history.then(|| self.state.history.clone()),
            tabs: it.tabs.then(|| {
                self.tabs.iter().filter(|t| !t.private && !is_internal(&t.url)).map(|t| t.url.clone()).collect()
            }),
            settings: it.settings.then(|| self.state.settings.clone()),
            secrets,
        })
    }

    // ------------------------------------------------------------ updates

    /// Remembers that the user did something (used to tell when they are away).
    pub fn touch(&mut self) {
        self.last_active = Instant::now();
    }

    pub fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
        self.touch();
        if !focused {
            self.dismiss_menu();
            self.mark_menu();
        }
    }

    pub fn quit_requested(&self) -> bool {
        self.quit
    }

    fn update_json(&self) -> Value {
        json!({
            "info": self.update,
            "version": update::VERSION,
            "build": update::build(),
            "arch": update::arch_label(),
            "enabled": update::repo().is_some(),
            "self": update::can_self_update(),
        })
    }

    fn push_updates(&self) {
        self.push_all_pages();
        self.push_chrome();
    }

    /// `user` is true when the person pressed "Check for updates" (a background check fails quietly).
    fn start_check(&mut self, user: bool) {
        if update::repo().is_none() {
            self.update = Status::Off;
            self.push_updates();
            return;
        }
        if self.busy || matches!(self.update, Status::Ready { .. }) {
            return;
        }
        self.busy = true;
        self.last_checked = Some(Instant::now());
        if user {
            self.update = Status::Checking;
            self.push_updates();
        }
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let result = update::check();
            let _ = px.send_event(UserEvent::Update(update::Msg::Checked { result, user }));
        });
    }

    fn start_download(&mut self, f: update::Found) {
        self.busy = true;
        self.update = Status::Downloading { version: f.version.clone(), percent: 0 };
        self.push_updates();
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let sender = px.clone();
            let res = update::download(&f, |pct| {
                let _ = sender.send_event(UserEvent::Update(update::Msg::Progress(pct)));
            });
            let _ = px.send_event(UserEvent::Update(update::Msg::Downloaded(res)));
        });
    }

    fn on_update(&mut self, m: update::Msg) {
        match m {
            update::Msg::Checked { result, user } => {
                self.busy = false;
                self.state.updates.last_check = Some(now_human());
                self.state.save();
                match result {
                    Err(message) => {
                        if user {
                            self.update = Status::Error { message };
                        } else if matches!(self.update, Status::Checking) {
                            self.update = Status::Idle;
                        }
                    }
                    Ok(None) => {
                        if !matches!(self.update, Status::Ready { .. }) {
                            self.update = Status::UpToDate;
                        }
                    }
                    Ok(Some(f)) => {
                        let already = matches!(self.update, Status::Ready { .. })
                            && self.found.as_ref().map(|x| x.build >= f.build).unwrap_or(false);
                        if !already {
                            self.found = Some(f.clone());
                            if update::can_self_update() && (user || self.state.updates.auto) {
                                self.start_download(f);
                            } else {
                                self.update = Status::Available {
                                    version: f.version.clone(),
                                    manual: !update::can_self_update(),
                                };
                            }
                        }
                    }
                }
            }
            update::Msg::Progress(p) => {
                if let Status::Downloading { percent, .. } = &mut self.update {
                    *percent = p;
                }
            }
            update::Msg::Downloaded(res) => {
                self.busy = false;
                match res {
                    Ok(path) => {
                        let version = self.found.as_ref().map(|f| f.version.clone()).unwrap_or_default();
                        self.ready = Some(path);
                        self.update = Status::Ready { version };
                    }
                    Err(message) => self.update = Status::Error { message },
                }
            }
        }
        self.push_updates();
    }

    /// Runs once a minute.
    fn on_tick(&mut self) {
        // Look for an update about every 6 hours.
        let due = self.last_checked.map(|t| t.elapsed() >= Duration::from_secs(6 * 3600)).unwrap_or(true);
        let quiet = matches!(self.update, Status::Idle | Status::UpToDate | Status::Error { .. });
        if due && quiet && self.state.updates.auto && update::repo().is_some() {
            self.start_check(false);
        }
        // Finish a downloaded update while the user is away.
        let away = !self.focused && self.last_active.elapsed() >= Duration::from_secs(10 * 60);
        if away && self.state.updates.idle_restart && matches!(self.update, Status::Ready { .. }) {
            self.apply_update();
        }
    }

    /// Starts the installer and quits. The open tabs come back on the next start.
    fn apply_update(&mut self) {
        let Some(path) = self.ready.clone() else { return };
        self.state.restore_tabs =
            self.tabs.iter().filter(|t| !t.private && !is_internal(&t.url)).map(|t| t.url.clone()).collect();
        self.state.save();
        match update::apply(&path) {
            Ok(()) => self.quit = true,
            Err(message) => {
                self.state.restore_tabs.clear();
                self.state.save();
                self.update = Status::Error { message };
                self.push_updates();
            }
        }
    }

    fn spawn_cloud<F>(&self, page: u32, work: F)
    where
        F: FnOnce() -> Result<CloudMsg, String> + Send + 'static,
    {
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let msg = work().unwrap_or_else(|error| CloudMsg::Failed { page, error });
            let _ = px.send_event(UserEvent::Cloud(msg));
        });
    }

    // ------------------------------------------------------------ passwords, addresses, default browser

    /// The vault, opened the first time it is needed. Opening it asks the system keychain for the key, so this is
    /// only called when there is a reason: a file already exists, or something is being saved.
    fn vault(&mut self) -> Result<&mut vault::Vault, String> {
        if self.vault.is_none() {
            if let Some(e) = &self.vault_err {
                return Err(e.clone());
            }
            match vault::Vault::open() {
                Ok(v) => {
                    self.vault = Some(v);
                    self.vault_err = None;
                }
                Err(e) => {
                    self.vault_err = Some(e.clone());
                    return Err(e);
                }
            }
        }
        self.vault.as_mut().ok_or_else(|| "The saved passwords are not available.".to_string())
    }

    /// A web page sent a message about a login or an address (see ui/autofill.js). `uri` is the address of the page
    /// that sent it, as the web view reports it; the message is only used when that is the page this tab shows.
    fn on_web_pw(&mut self, tab: u32, uri: &str, body: &str) {
        let Some(origin) = passwords::site_origin(uri) else { return };
        let Some((tab_url, private)) = self.tabs.iter().find(|t| t.id == tab).map(|t| (t.url.clone(), t.private))
        else {
            return;
        };
        if passwords::site_origin(&tab_url).as_deref() != Some(origin.as_str()) {
            return;
        }
        let Some(json_text) = body.strip_prefix(passwords::WEB_PREFIX) else { return };
        let Ok(v) = serde_json::from_str::<Value>(json_text) else { return };
        match v["t"].as_str().unwrap_or("") {
            "focus" => self.web_focus(tab, &origin, &v),
            "hide" => {
                if self.menu.is_some()
                    && self.menu_kind == MenuKind::Fill
                    && self.fill_ctx.as_ref().map(|c| c.tab == tab).unwrap_or(false)
                {
                    self.menu = None;
                    self.fill_ctx = None;
                }
            }
            "cred" => self.web_cred(tab, private, &origin, &v),
            "loaded" => self.web_loaded(tab, v["pw"].as_bool().unwrap_or(true)),
            _ => {}
        }
    }

    /// A login or address field of the page got focus: show the saved ones under it, outside the page.
    fn web_focus(&mut self, tab: u32, origin: &str, v: &Value) {
        if tab != self.active {
            return;
        }
        let addr = v["k"].as_str() == Some("addr");
        let on = if addr { self.state.settings.autofill_addresses } else { self.state.settings.autofill_passwords };
        // Nothing is saved yet: nothing to suggest, and the keychain is not asked.
        if !on || !vault::exists() {
            return;
        }
        // A menu the person opened stays; an earlier list of suggestions is replaced.
        if self.menu.is_some() && self.menu_kind != MenuKind::Fill {
            return;
        }
        if self.vault().is_err() {
            return;
        }
        let items: Vec<Value> = {
            let Some(vt) = self.vault.as_ref() else { return };
            if addr {
                vt.data
                    .addresses
                    .iter()
                    .map(|a| {
                        let sub = passwords::address_line("", &a.street, &a.city, &a.email);
                        let label = if a.name.is_empty() { sub.clone() } else { a.name.clone() };
                        json!({ "id": a.id, "label": label, "sub": if a.name.is_empty() { String::new() } else { sub } })
                    })
                    .collect()
            } else {
                let rows = vt.rows();
                passwords::matches(&rows, origin)
                    .into_iter()
                    .filter_map(|id| vt.login(id))
                    .map(|l| {
                        json!({
                            "id": l.id,
                            "label": if l.username.is_empty() { "(no user name)".to_string() } else { l.username.clone() },
                            "sub": "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"
                        })
                    })
                    .collect()
            }
        };
        if items.is_empty() {
            return;
        }
        let nums: Vec<f64> =
            v["r"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
        if nums.len() != 4 || nums.iter().any(|n| !n.is_finite() || n.abs() > 100_000.0) {
            return;
        }
        let zoom = self.tabs.iter().find(|t| t.id == tab).map(|t| t.zoom).unwrap_or(1.0);
        let (cx, cy, cw, ch) = self.content_rect();
        let bw = (nums[2] * zoom).clamp(280.0, 420.0).min(cw);
        let bh = 40.0 + (items.len().min(5) as f64) * 46.0 + 46.0;
        let mut y = cy + (nums[1] + nums[3]) * zoom + 2.0;
        if y + bh > cy + ch {
            // No room below the field: the list goes above it.
            y = (cy + nums[1] * zoom - bh - 2.0).max(cy);
        }
        let x = (cx + nums[0] * zoom).clamp(cx, (cx + cw - bw).max(cx));
        self.menu = None;
        self.fill_box = (x, y, bw, bh);
        self.fill_ctx = Some(FillCtx { tab, origin: origin.to_string(), addr });
        let data = json!({
            "mode": "fill", "kind": if addr { "addr" } else { "login" },
            "host": passwords::host_label(origin), "items": items
        });
        self.open_pw_popup(MenuKind::Fill, data);
    }

    /// The person sent a login form: keep it until the page has shown that the login worked (see web_loaded).
    fn web_cred(&mut self, tab: u32, private: bool, origin: &str, v: &Value) {
        let Some(user) = passwords::clean_username(v["u"].as_str().unwrap_or("")) else { return };
        let Some(pass) = passwords::clean_password(v["p"].as_str().unwrap_or("")) else { return };
        // With no file there is nothing saved and nothing in the never list, and the keychain is left alone.
        if vault::exists() && self.vault().is_err() {
            return;
        }
        let never: Vec<String> = self.vault.as_ref().map(|vt| vt.data.never.clone()).unwrap_or_default();
        if !passwords::may_offer(private, self.state.settings.offer_save_passwords, &never, origin) {
            return;
        }
        let kind = {
            let rows = self.vault.as_ref().map(|vt| vt.rows()).unwrap_or_default();
            passwords::classify(&rows, origin, &user, &pass)
        };
        self.pending_pw = match kind {
            passwords::Save::Same => None,
            k => Some(PendingPw {
                tab,
                origin: origin.to_string(),
                user,
                pass,
                update: matches!(k, passwords::Save::Update(_)),
                at: Instant::now(),
                shown: false,
            }),
        };
    }

    /// A page finished loading. If a login was just sent and this page has no password field any more, the login
    /// probably worked: ask whether to save it. (A page that still asks for a password means it did not.)
    fn web_loaded(&mut self, tab: u32, has_pw_field: bool) {
        let Some(p) = &self.pending_pw else { return };
        if p.tab != tab || p.shown {
            return;
        }
        if p.at.elapsed() > Duration::from_secs(40) {
            self.pending_pw = None;
            return;
        }
        if has_pw_field || tab != self.active {
            return;
        }
        if self.menu.is_some() && self.menu_kind != MenuKind::Fill {
            return;
        }
        let data = json!({
            "mode": "save", "host": passwords::host_label(&p.origin), "user": p.user, "update": p.update
        });
        if let Some(p) = self.pending_pw.as_mut() {
            p.shown = true;
        }
        self.menu = None;
        self.fill_ctx = None;
        self.open_pw_popup(MenuKind::SavePw, data);
    }

    // ------------------------------------------------------------ languages and translating

    /// What the page script of a tab sends: "rmtr:" (the language of the page), "rmts:" (a new page began; nothing
    /// left to send) and "rmtx:" (text to translate). The address comes from the web view, not from the message:
    /// only the page that is shown in the tab speaks for it.
    fn on_web_tr(&mut self, tab: u32, uri: &str, body: &str) {
        let Some(origin) = translate::origin_of(uri) else { return };
        let Some(tab_url) = self.tabs.iter().find(|t| t.id == tab).map(|t| t.url.clone()) else { return };
        if translate::origin_of(&tab_url).as_deref() != Some(origin.as_str()) {
            return;
        }
        if let Some(j) = body.strip_prefix(translate::STATUS_PREFIX) {
            self.on_tr_status(tab, j);
        } else if let Some(j) = body.strip_prefix(translate::TEXT_PREFIX) {
            self.on_tr_text(tab, j);
        } else if let Some(j) = body.strip_prefix(translate::WEB_PREFIX) {
            self.on_tr_language(tab, j);
        }
    }

    /// "A new page began" or "all the text found so far is translated".
    fn on_tr_status(&mut self, tab: u32, json_text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json_text) else { return };
        let Some(pid) = v["pid"].as_str().and_then(translate::clean_pid) else { return };
        let run = v["run"].as_u64().unwrap_or(0) as u32;
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) else { return };
        match v["s"].as_str().unwrap_or("") {
            "fresh" => {
                if t.tr.fresh(&pid) {
                    // What a box said was about the page that is gone.
                    if self.menu.is_some()
                        && self.menu_kind == MenuKind::Translate
                        && self.pending_tr.as_ref().map(|p| p.tab) == Some(tab)
                    {
                        self.menu = None;
                        self.pending_tr = None;
                    }
                    self.push_chrome();
                }
            }
            "idle" => {
                if t.tr.finished(&pid, run) {
                    self.tr_refresh(tab);
                }
            }
            _ => {}
        }
    }

    /// The page script looked at the language of the page. Decides between: nothing, asking, translating by itself.
    fn on_tr_language(&mut self, tab: u32, json_text: &str) {
        let (on, langs, chosen, always, never) = {
            let s = &self.state.settings;
            (
                s.use_translate,
                s.languages.clone(),
                s.translate_target.clone(),
                s.translate_always.clone(),
                s.translate_never.clone(),
            )
        };
        if !on {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(json_text) else { return };
        let Some(lang) = translate::page_language(v["tag"].as_str().unwrap_or(""), v["script"].as_str().unwrap_or(""))
        else {
            return;
        };
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) else { return };
        // A page that is being translated (or was, or failed) is not looked at again: its lang tag is the target now.
        if t.tr.phase != translate::Phase::Idle {
            return;
        }
        t.tr.lang = lang.clone();
        let (url, private) = (t.url.clone(), t.private);
        // A private tab sends nothing to Google by itself, and a tab in the background is not interrupted.
        if private || tab != self.active || !translate::can_translate(&url) {
            return;
        }
        let target = translate::target(&chosen, &langs);
        match translate::decide(&lang, &langs, &target, &always, &never) {
            translate::Action::Nothing => {}
            translate::Action::Auto => self.start_translation(tab, &target),
            translate::Action::Offer => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                    t.tr.offered = true;
                    t.tr.target = target;
                }
                self.push_chrome();
                if self.menu.is_none() {
                    self.open_tr_box(tab, false);
                }
            }
        }
    }

    /// A batch of text of the page. It is only taken while a translation is going on (the person asked for it, or
    /// the language is on the "always" list), and only as much as the page's budget allows.
    fn on_tr_text(&mut self, tab: u32, json_text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(json_text) else { return };
        let Some(pid) = v["pid"].as_str().and_then(translate::clean_pid) else { return };
        let run = v["run"].as_u64().unwrap_or(0) as u32;
        let id = v["id"].as_u64().unwrap_or(0) as u32;
        let Some(list) = v["q"].as_array() else { return };
        let lines: Vec<String> = list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        if lines.len() != list.len() {
            return;
        }
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) else { return };
        t.tr.adopt(&pid);
        if !t.tr.accepts(&pid, run) {
            return;
        }
        if translate::check_batch(&lines).is_err() {
            self.tr_fail(tab, run, "This page sent text that cannot be translated.");
            return;
        }
        if !t.tr.spend(translate::batch_chars(&lines)) {
            // Too much text on this page: what is translated stays, and no more is sent.
            let _ = t.view.evaluate_script(&format!("window.__rmTr&&window.__rmTr.skip({run})"));
            self.tr_refresh(tab);
            return;
        }
        let source = translate::source_code(&t.tr.lang);
        let target = translate::google_code(&t.tr.target).unwrap_or_else(|| "en".to_string());
        self.spawn_cloud(tab, move || {
            let deadline = Instant::now() + Duration::from_secs(25);
            let mut get = |url: &str| google_get(url);
            Ok(match translate::translate_batch(&lines, &source, &target, &mut get, deadline) {
                Ok(out) => CloudMsg::Translated { tab, run, id, out },
                Err(error) => CloudMsg::TranslateFailed { tab, run, error },
            })
        });
    }

    /// Translates the page of a tab into `target` (a language code), in place.
    fn start_translation(&mut self, tab: u32, target: &str) {
        let Some(i) = self.tabs.iter().position(|t| t.id == tab) else { return };
        let to = translate::clean_code(target).map(|c| translate::base(&c)).unwrap_or_else(|| "en".to_string());
        if !translate::can_translate(&self.tabs[i].url) {
            let t = &mut self.tabs[i];
            t.tr.offered = true;
            t.tr.target = to;
            t.tr.phase = translate::Phase::Failed;
            t.tr.error =
                "Only pages on the public web can be translated. The text of this one would be sent to Google.".into();
            self.tr_refresh(tab);
            return;
        }
        let run = self.tabs[i].tr.start(&to);
        let arg = serde_json::to_string(&to).unwrap_or_else(|_| "\"en\"".to_string());
        let _ = self.tabs[i].view.evaluate_script(&format!("window.__rmTr&&window.__rmTr.start({run},{arg})"));
        self.tr_refresh(tab);
    }

    /// Shows the page of a tab as it was (the original text is kept by the page).
    fn restore_translation(&mut self, tab: u32) {
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) else { return };
        let run = t.tr.restore();
        let _ = t.view.evaluate_script(&format!("window.__rmTr&&window.__rmTr.restore({run})"));
        self.tr_refresh(tab);
    }

    /// Translating did not work: the page goes back to the way it was and the box says why.
    fn tr_fail(&mut self, tab: u32, run: u32, msg: &str) {
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) else { return };
        if t.tr.failed(run, msg) {
            let _ = t.view.evaluate_script(&format!("window.__rmTr&&window.__rmTr.fail({run})"));
            self.tr_refresh(tab);
        }
    }

    /// The address bar's button and, when it is open, the translate box show what the tab's state is now.
    fn tr_refresh(&mut self, tab: u32) {
        self.push_chrome();
        if self.menu_kind == MenuKind::Translate && self.pending_tr.as_ref().map(|p| p.tab) == Some(tab) {
            let data = self.tr_box_data(tab, false, false);
            if let Some(m) = self.menu.as_ref() {
                let _ = m.evaluate_script(&format!("window.__setPW&&window.__setPW({data})"));
            }
        }
    }

    /// What the translate box shows. `with_targets` adds the list of languages (the box keeps it between updates).
    fn tr_box_data(&self, tab: u32, focus: bool, with_targets: bool) -> Value {
        let s = &self.state.settings;
        let (tr, private) = match self.tabs.iter().find(|t| t.id == tab) {
            Some(t) => (t.tr.clone(), t.private),
            None => (translate::TabTr::default(), false),
        };
        let target =
            if tr.target.is_empty() { translate::target(&s.translate_target, &s.languages) } else { tr.target.clone() };
        let base = translate::base(&tr.lang);
        let on = |list: &Vec<String>| !base.is_empty() && list.iter().any(|c| translate::base(c) == base);
        let phase = match tr.phase {
            translate::Phase::Idle => "offer",
            translate::Phase::Working => "busy",
            translate::Phase::Done => "done",
            translate::Phase::Failed => "err",
        };
        let lang_name = if tr.lang.is_empty() { String::new() } else { translate::name(&tr.lang) };
        let mut v = json!({
            "mode": "tr",
            "phase": phase,
            "lang": tr.lang,
            "langName": lang_name,
            "target": target,
            "targetName": translate::name(&target),
            "always": on(&s.translate_always),
            "never": on(&s.translate_never),
            "err": tr.error,
            "limited": tr.limited,
            "private": private,
            "focus": focus,
        });
        if with_targets {
            let list: Vec<Value> = translate::targets().iter().map(|(c, n)| json!([c, n])).collect();
            v["targets"] = Value::Array(list);
        }
        v
    }

    /// Opens the translate box for a tab. `focus` is true when the person opened it.
    fn open_tr_box(&mut self, tab: u32, focus: bool) {
        if self.menu.is_some() {
            return;
        }
        self.pending_tr = Some(PendingTr { tab });
        let data = self.tr_box_data(tab, focus, true);
        self.open_pw_popup(MenuKind::Translate, data);
    }

    /// The translate button of the address bar, and "Translate page" in the menu.
    fn translate_active(&mut self) {
        let tab = self.active;
        if self.tabs.iter().find(|t| t.id == tab).map(|t| is_internal(&t.url)).unwrap_or(true) {
            return;
        }
        self.open_tr_box(tab, true);
    }

    /// "Translate" (into the language shown) or a language picked from the list, in the box.
    fn tr_box_go(&mut self, code: Option<String>) {
        let Some(tab) = self.pending_tr.as_ref().map(|p| p.tab) else { return };
        let target = match code {
            Some(c) => c,
            None => {
                let s = &self.state.settings;
                match self.tabs.iter().find(|t| t.id == tab).map(|t| t.tr.target.clone()) {
                    Some(t) if !t.is_empty() => t,
                    _ => translate::target(&s.translate_target, &s.languages),
                }
            }
        };
        self.start_translation(tab, &target);
    }

    /// "Always translate <language>" and "Never translate <language>" in the box: each one switches on and off.
    /// Choosing "always" translates the page at once; choosing "never" shows the original.
    fn tr_box_list(&mut self, always: bool) {
        let Some(tab) = self.pending_tr.as_ref().map(|p| p.tab) else { return };
        let Some((lang, phase, target)) =
            self.tabs.iter().find(|t| t.id == tab).map(|t| (t.tr.lang.clone(), t.tr.phase, t.tr.target.clone()))
        else {
            return;
        };
        let b = translate::base(&lang);
        if b.is_empty() {
            return;
        }
        let (now_on, target_now) = {
            let st = &mut self.state.settings;
            let (list, other) = if always {
                (&mut st.translate_always, &mut st.translate_never)
            } else {
                (&mut st.translate_never, &mut st.translate_always)
            };
            if list.iter().any(|c| translate::base(c) == b) {
                list.retain(|c| translate::base(c) != b);
                (false, translate::target(&st.translate_target, &st.languages))
            } else {
                translate::put_on_list(list, other, &b);
                (true, translate::target(&st.translate_target, &st.languages))
            }
        };
        self.state.save();
        self.push_all_pages();
        let working = matches!(phase, translate::Phase::Working | translate::Phase::Done);
        if always && now_on && !working {
            let to = if target.is_empty() { target_now } else { target };
            self.start_translation(tab, &to);
        } else if !always && now_on && working {
            self.restore_translation(tab);
        } else {
            self.tr_refresh(tab);
        }
    }

    /// Opens the list of suggestions or the "save password?" box. They are web views of the browser's own pages,
    /// so a web page can neither click them nor read them. The list does not take the keyboard from the page.
    fn open_pw_popup(&mut self, kind: MenuKind, data: Value) {
        if self.menu.is_some() {
            return;
        }
        self.menu_kind = kind;
        let url = format!("{}#theme={}", internal("pwpopup"), self.state.settings.theme);
        let init = format!("window.__PW={};", data);
        // "Save password?" and a box the person opened take the keyboard (Esc closes them); a translate offer that
        // appears by itself does not, so it never interrupts typing in the page.
        let take_focus =
            kind == MenuKind::SavePw || (kind == MenuKind::Translate && data["focus"].as_bool() == Some(true));
        let p = self.proxy.clone();
        let builder = with_lang_args(WebViewBuilder::new())
            .with_bounds(self.menu_rect())
            .with_focused(take_focus)
            .with_url(url)
            .with_custom_protocol("app".into(), |_, req| serve(&req))
            .with_ipc_handler(move |req: Request<String>| {
                if is_internal(&req.uri().to_string()) {
                    let _ = p.send_event(UserEvent::Ipc { from: Source::Menu, msg: req.into_body() });
                }
            })
            .with_initialization_script(init.as_str());
        let view = attach(builder, &self.window, &self.surface);
        if take_focus {
            let _ = view.focus();
        }
        self.menu = Some(view);
    }

    /// The person clicked a saved login or address in the list: fill it into the page, if the tab still shows the
    /// same site the list was made for.
    fn do_fill(&mut self, item: u32) {
        let Some(ctx) = self.fill_ctx.take() else { return };
        self.menu = None;
        let Some(t) = self.tabs.iter().find(|t| t.id == ctx.tab) else { return };
        if passwords::site_origin(&t.url).as_deref() != Some(ctx.origin.as_str()) {
            return;
        }
        let script = {
            let Some(vt) = self.vault.as_ref() else { return };
            if ctx.addr {
                let Some(a) = vt.data.addresses.iter().find(|a| a.id == item) else { return };
                let obj = json!({
                    "name": a.name, "org": a.org, "street": a.street, "city": a.city, "state": a.state,
                    "postal": a.postal, "country": a.country, "phone": a.phone, "email": a.email
                });
                format!("window.__rmFillAddr&&window.__rmFillAddr({},{})", json!(ctx.origin), obj)
            } else {
                let Some(l) = vt.login(item) else { return };
                // A login is only ever filled into the site it was saved for.
                if l.origin != ctx.origin {
                    return;
                }
                format!(
                    "window.__rmFillLogin&&window.__rmFillLogin({},{},{})",
                    json!(ctx.origin),
                    json!(l.username),
                    json!(l.password)
                )
            }
        };
        let _ = t.view.evaluate_script(&only_at(&ctx.origin, &script));
        let _ = t.view.focus();
    }

    /// "Save" in the "Save password?" box.
    fn pw_save(&mut self) {
        self.menu = None;
        let Some(p) = self.pending_pw.take() else { return };
        let saved = self.vault().and_then(|vt| vt.add_login(&p.origin, &p.user, &p.pass, &now_human()));
        if saved.is_ok() {
            self.vault_err = None;
        }
        self.push_all_pages();
    }

    /// "Never for this site" in the "Save password?" box.
    fn pw_never(&mut self) {
        self.menu = None;
        let Some(p) = self.pending_pw.take() else { return };
        let _ = self.vault().and_then(|vt| vt.add_never(&p.origin));
        self.push_all_pages();
    }

    /// Asks the system whether RM Browser is the default browser (and with `make`, first takes the person to where
    /// that is chosen). The answer comes back as CloudMsg::DefaultBrowser.
    fn start_default_check(&mut self, page: u32, make: bool) {
        if self.default_checking {
            return;
        }
        self.default_checking = true;
        self.spawn_cloud(page, move || {
            let out = if make { Some(defaultbrowser::make_default()) } else { None };
            let status =
                if matches!(&out, Some(o) if o.done) { defaultbrowser::Status::Yes } else { defaultbrowser::check() };
            Ok(CloudMsg::DefaultBrowser { page, status, msg: out.map(|o| o.msg) })
        });
        self.push_all_pages();
    }

    fn on_page(&mut self, id: u32, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let flag = v["value"].as_bool().unwrap_or(false);
        let cmd = v["cmd"].as_str().unwrap_or("");
        // Ctrl+T and the like have a secret of their own.
        if cmd == "tabKey" {
            if id == self.active {
                self.tab_key(v);
            }
            return;
        }
        // Ctrl+Tab and a click in the page (KEY_JS, PAGE_JS) carry nothing and need no secret; all else does.
        if !matches!(cmd, "nextTab" | "prevTab" | "dismissMenu") && v["pt"].as_str() != Some(page_token()) {
            return;
        }
        match cmd {
            // a press anywhere on the page closes the menu or the list of suggestions, on the browser's own pages too
            "dismissMenu" => self.dismiss_menu(),
            "getState" => self.push_state(id),
            "openPdf" => self.open_internal("pdf"),
            // the section of Settings the tab is at now, for the address bar
            "at" => self.settings_at(id, v["hash"].as_str().unwrap_or("")),
            "checkUpdate" => self.start_check(true),
            "downloadUpdate" => {
                if let Some(f) = self.found.clone() {
                    if !update::can_self_update() {
                        let _ = open::that(&f.url);
                    } else if !self.busy {
                        self.start_download(f);
                    }
                }
            }
            "restartUpdate" => self.apply_update(),
            "setUpdateAuto" => {
                self.state.updates.auto = flag;
                self.state.save();
                self.push_all_pages();
            }
            "setUpdateIdle" => {
                self.state.updates.idle_restart = flag;
                self.state.save();
                self.push_all_pages();
            }
            "search" | "openUrl" => {
                let text = s("text");
                self.go_in(id, &text);
            }
            "startFresh" => self.go_in(id, "about:newtab"),
            "defaultCheck" => self.start_default_check(id, false),
            "defaultMake" => self.start_default_check(id, true),
            // The lists of passwords and addresses: the page asks for the vault to be opened when it needs it.
            "vaultOpen" => {
                if self.vault.is_none() && vault::exists() {
                    let _ = self.vault();
                }
                self.push_all_pages();
            }
            "vaultRetry" => {
                self.vault = None;
                self.vault_err = None;
                if vault::exists() {
                    let _ = self.vault();
                }
                self.push_all_pages();
            }
            // Only for a file that cannot be opened: delete it and start with an empty list.
            "vaultReset" => {
                match vault::reset() {
                    Ok(()) => {
                        self.vault = None;
                        self.vault_err = None;
                        self.pending_pw = None;
                        // so that the next backup leaves the copy in OneDrive alone
                        self.state.backup.items.passwords = false;
                        self.state.save();
                        self.toast(id, "Saved passwords and addresses deleted");
                    }
                    Err(e) => self.toast(id, &e),
                }
                self.push_all_pages();
            }
            "pwAdd" => {
                let Some(origin) = passwords::origin_from_input(&s("site")) else {
                    self.toast(
                        id,
                        "Enter a website address, such as example.com. Only secure (https) sites can be saved.",
                    );
                    return;
                };
                let Some(user) = passwords::clean_username(&s("username")) else {
                    self.toast(id, "That user name is not valid.");
                    return;
                };
                let Some(pass) = passwords::clean_password(&s("password")) else {
                    self.toast(id, "Enter a password.");
                    return;
                };
                match self.vault().and_then(|vt| vt.add_login(&origin, &user, &pass, &now_human())) {
                    Ok(_) => {
                        self.vault_err = None;
                        self.send_page(id, json!({ "type": "pwSaved" }));
                        self.toast(id, "Password saved");
                    }
                    Err(e) => self.toast(id, &e),
                }
                self.push_all_pages();
            }
            "pwEdit" => {
                let eid = v["id"].as_u64().unwrap_or(0) as u32;
                let Some(user) = passwords::clean_username(&s("username")) else {
                    self.toast(id, "That user name is not valid.");
                    return;
                };
                let raw = s("password");
                let pass = if raw.is_empty() {
                    None
                } else {
                    match passwords::clean_password(&raw) {
                        Some(p) => Some(p),
                        None => {
                            self.toast(id, "That password is not valid.");
                            return;
                        }
                    }
                };
                match self.vault().and_then(|vt| vt.edit_login(eid, &user, pass.as_deref(), &now_human())) {
                    Ok(()) => {
                        self.send_page(id, json!({ "type": "pwSaved" }));
                        self.toast(id, "Password updated");
                    }
                    Err(e) => self.toast(id, &e),
                }
                self.push_all_pages();
            }
            "pwDelete" => {
                let eid = v["id"].as_u64().unwrap_or(0) as u32;
                if let Err(e) = self.vault().and_then(|vt| vt.delete_login(eid)) {
                    self.toast(id, &e);
                }
                self.push_all_pages();
            }
            "pwNeverRemove" => {
                let o = s("origin");
                if let Err(e) = self.vault().and_then(|vt| vt.remove_never(&o)) {
                    self.toast(id, &e);
                }
                self.push_all_pages();
            }
            // The one way a saved password reaches a page: the person pressed Show or Copy on the Passwords page.
            "pwReveal" => {
                let eid = v["id"].as_u64().unwrap_or(0) as u32;
                let pass = self.vault().ok().and_then(|vt| vt.login(eid).map(|l| l.password.clone()));
                match pass {
                    Some(password) => self.send_page(
                        id,
                        json!({ "type": "pwSecret", "id": eid, "password": password, "copy": v["copy"].as_bool().unwrap_or(false) }),
                    ),
                    None => self.toast(id, "That password is not saved any more."),
                }
            }
            "addrSave" => {
                let eid = v["id"].as_u64().unwrap_or(0) as u32;
                let f = |k: &str| v["a"][k].as_str().unwrap_or("").to_string();
                let a = vault::Address {
                    id: 0,
                    name: f("name"),
                    org: f("org"),
                    street: f("street"),
                    city: f("city"),
                    state: f("state"),
                    postal: f("postal"),
                    country: f("country"),
                    phone: f("phone"),
                    email: f("email"),
                };
                match self.vault().and_then(|vt| vt.save_address(eid, a)) {
                    Ok(()) => {
                        self.vault_err = None;
                        self.send_page(id, json!({ "type": "addrSaved" }));
                    }
                    Err(e) => self.toast(id, &e),
                }
                self.push_all_pages();
            }
            "addrDelete" => {
                let eid = v["id"].as_u64().unwrap_or(0) as u32;
                if let Err(e) = self.vault().and_then(|vt| vt.delete_address(eid)) {
                    self.toast(id, &e);
                }
                self.push_all_pages();
            }
            "setSetting" => {
                let key = v["key"].as_str().unwrap_or("").to_string();
                let text = s("value");
                {
                    let st = &mut self.state.settings;
                    match key.as_str() {
                        "theme" if ["System", "Light", "Dark"].contains(&text.as_str()) => st.theme = text,
                        "engine" if ["Google", "DuckDuckGo", "Bing", "Ecosia"].contains(&text.as_str()) => {
                            st.engine = text
                        }
                        "bookmarks_bar" if ["always", "newtab", "never"].contains(&text.as_str()) => {
                            st.bookmarks_bar = text
                        }
                        "https_only" => st.https_only = flag,
                        "block_trackers" => st.block_trackers = flag,
                        "block_ads" => st.block_ads = flag,
                        "block_popups" => st.block_popups = flag,
                        "hide_cookie_popups" => st.hide_cookie_popups = flag,
                        "dark_pages" => st.dark_pages = flag,
                        "claude_usage" => st.claude_usage = flag,
                        "pdf_editor" => st.pdf_editor = flag,
                        "show_home" => st.show_home = flag,
                        "ui_language" if crate::state::UI_LANGUAGES.contains(&text.as_str()) => st.ui_language = text,
                        "home_url" => st.home_url = text.trim().to_string(),
                        "show_sync_button" => st.show_sync_button = flag,
                        "show_tab_search" => st.show_tab_search = flag,
                        "vertical_tabs" => st.vertical_tabs = flag,
                        "ctrl_tab_recent" => st.ctrl_tab_recent = flag,
                        "hover_cards" => st.hover_cards = flag,
                        "suggest_search" => st.suggest_search = flag,
                        "page_zoom" => st.page_zoom = text.trim().parse::<u32>().unwrap_or(100).clamp(25, 300),
                        "system_titlebar" => st.system_titlebar = flag,
                        "ask_download_location" => st.ask_download_location = flag,
                        "show_downloads_done" => st.show_downloads_done = flag,
                        "perm_location" if ["ask", "block"].contains(&text.as_str()) => st.perm_location = text,
                        "perm_camera" if ["ask", "block"].contains(&text.as_str()) => st.perm_camera = text,
                        "perm_microphone" if ["ask", "block"].contains(&text.as_str()) => st.perm_microphone = text,
                        "perm_notifications" if ["ask", "block"].contains(&text.as_str()) => {
                            st.perm_notifications = text
                        }
                        "offer_save_passwords" => st.offer_save_passwords = flag,
                        "autofill_passwords" => st.autofill_passwords = flag,
                        "autofill_addresses" => st.autofill_addresses = flag,
                        "spell_check" => st.spell_check = flag,
                        "use_translate" => st.use_translate = flag,
                        _ => {}
                    }
                }
                if key == "page_zoom" {
                    self.apply_page_zoom();
                }
                // Open tabs are made again with the new add-on settings when they are next used.
                if matches!(
                    key.as_str(),
                    "block_trackers"
                        | "block_ads"
                        | "block_popups"
                        | "hide_cookie_popups"
                        | "dark_pages"
                        | "claude_usage"
                        | "spell_check"
                        | "use_translate"
                ) {
                    self.bump_addons();
                }
                if key == "system_titlebar" {
                    self.apply_frame();
                }
                self.menu = None;
                self.state.save();
                self.layout();
                self.push_chrome();
                self.push_all_pages();
            }
            // Languages: the preferred languages and the Google Translate lists. Open tabs are made again with the new
            // settings when they are next used.
            "langAdd" | "langRemove" | "langMove" | "trAdd" | "trRemove" | "trTarget" => {
                let code = s("code");
                let list = s("list");
                let st = &mut self.state.settings;
                match v["cmd"].as_str().unwrap_or("") {
                    "langAdd" => {
                        translate::add_language(&mut st.languages, &code);
                    }
                    "langRemove" => {
                        translate::remove_language(&mut st.languages, &code);
                    }
                    "langMove" => {
                        translate::move_language(&mut st.languages, &code, &s("how"));
                    }
                    "trAdd" => {
                        if list == "never" {
                            translate::put_on_list(&mut st.translate_never, &mut st.translate_always, &code);
                        } else {
                            translate::put_on_list(&mut st.translate_always, &mut st.translate_never, &code);
                        }
                    }
                    "trRemove" => {
                        let b = translate::base(&code);
                        let l = if list == "never" { &mut st.translate_never } else { &mut st.translate_always };
                        l.retain(|c| translate::base(c) != b);
                    }
                    _ => st.translate_target = translate::clean_code(&code).unwrap_or_default(),
                }
                self.bump_addons();
                self.state.save();
                self.push_all_pages();
            }
            // Quit and start again so that new start-up options (the languages) are used. The tabs come back, like after
            // an update.
            "restartApp" => {
                self.state.restore_tabs =
                    self.tabs.iter().filter(|t| !t.private && !is_internal(&t.url)).map(|t| t.url.clone()).collect();
                self.state.save();
                launch::relaunch_after_exit();
                self.quit = true;
            }
            // Pause the add-ons on a site (or turn them back on), from the Extensions section.
            "addonSite" => {
                let raw = s("host");
                let host = if raw.contains("://") {
                    url::Url::parse(raw.trim()).ok().and_then(|u| u.host_str().map(String::from))
                } else {
                    Some(raw)
                };
                match host.and_then(|h| crate::state::clean_site(&h)) {
                    Some(h) => {
                        let off = v["off"].as_bool().unwrap_or(true);
                        let list = &mut self.state.settings.addon_off_sites;
                        list.retain(|x| *x != h);
                        if off {
                            list.push(h);
                        }
                        list.truncate(200);
                        self.bump_addons();
                        self.state.save();
                        self.push_all_pages();
                    }
                    None => self.toast(id, "That is not a site address. Try something like example.com"),
                }
            }
            "nextTab" => self.cycle_tab(false),
            "prevTab" => self.cycle_tab(true),
            "setItem" => {
                let it = &mut self.state.backup.items;
                match v["key"].as_str().unwrap_or("") {
                    "bookmarks" => it.bookmarks = flag,
                    "history" => it.history = flag,
                    "tabs" => it.tabs = flag,
                    "settings" => it.settings = flag,
                    // only off: turning it on needs a backup password ("bkPassword")
                    "passwords" if !flag => {
                        it.passwords = false;
                        if vault::exists() {
                            if let Ok(vt) = self.vault() {
                                vt.data.backup_lock = None;
                                let _ = vt.save();
                            }
                        }
                    }
                    _ => {}
                }
                self.state.save();
                self.push_all_pages();
            }
            "setFrequency" => {
                self.state.backup.frequency = s("value");
                self.state.save();
                self.push_all_pages();
            }
            "setWifi" => {
                self.state.backup.wifi_only = flag;
                self.state.save();
                self.push_all_pages();
            }
            "clearHistory" => {
                self.state.history.clear();
                self.state.save();
                self.push_all_pages();
                self.toast(id, "Browsing history cleared");
            }
            "removeBookmark" => {
                let url = s("url");
                self.state.bookmarks.retain(|b| b.url != url);
                self.state.save();
                self.push_chrome();
                self.push_all_pages();
            }
            "openDownloads" => {
                let _ = open::that(download_folder(&self.state.settings.download_dir));
            }
            // "Open file". A file that could run a program is opened only after the person said so again.
            "downloadOpen" => {
                let Some(i) = self.find_download(v) else { return };
                let d = self.state.downloads[i].clone();
                if d.status == "downloading" || d.status == "failed" {
                    return;
                }
                match files::file_path(&d.folder, &d.name).filter(|p| !d.removed && p.is_file()) {
                    Some(path) => {
                        if files::can_run(&d.name) && v["run"].as_bool() != Some(true) {
                            let key = json!({ "name": d.name, "folder": d.folder, "time": d.time });
                            self.send_page(id, json!({ "type": "dlConfirm", "item": key }));
                        } else if open::that_detached(&path).is_err() {
                            self.toast(id, "No program on this computer could open that file");
                        }
                    }
                    None => {
                        self.state.downloads[i].removed = true;
                        self.state.save();
                        self.push_all_pages();
                        self.toast(id, "That file is not there any more");
                    }
                }
            }
            "sitePerm" => {
                let perm = sites::PERMS.iter().position(|p| Some(*p) == v["perm"].as_str());
                let value = ["ask", "allow", "block"].iter().position(|w| Some(*w) == v["value"].as_str());
                if let (Some(p), Some(w)) = (perm, value) {
                    sites::set_choice(&mut self.state.settings, &s("site"), p, w as u8);
                    self.state.save();
                    self.push_all_pages();
                }
            }
            "siteReset" => {
                if let Some(site) = crate::state::clean_site(&s("site")) {
                    self.state.settings.site_perms.remove(&site);
                    self.state.settings.site_notif.remove(&site);
                    self.state.save();
                    self.push_all_pages();
                }
            }
            "siteResetAll" => {
                self.state.settings.site_perms.clear();
                self.state.settings.site_notif.clear();
                self.state.save();
                self.push_all_pages();
            }
            // The system's own page about notifications (Windows, or a Linux desktop that has one).
            "notifSettings" => {
                if !open_notification_settings() {
                    self.toast(id, "Open your system settings, then Notifications");
                }
            }
            // The Downloads page: Open containing folder, Delete file, remove from the list, Clear all. The page names an
            // entry by its name, folder and time; the file's place comes from the saved entry, never from the page.
            "downloadShow" => {
                let Some(i) = self.find_download(v) else { return };
                let d = self.state.downloads[i].clone();
                match files::file_path(&d.folder, &d.name).filter(|p| !d.removed && p.exists()) {
                    Some(path) => {
                        if !files::reveal(&path) {
                            if let Some(dir) = path.parent() {
                                let _ = open::that(dir);
                            }
                        }
                    }
                    None => {
                        self.state.downloads[i].removed = true;
                        self.state.save();
                        self.push_all_pages();
                        self.toast(id, "That file is not there any more");
                    }
                }
            }
            "downloadDelete" => {
                let Some(i) = self.find_download(v) else { return };
                let d = self.state.downloads[i].clone();
                let Some(path) = files::file_path(&d.folder, &d.name) else {
                    self.toast(id, "RM Browser cannot tell where that file is");
                    return;
                };
                match std::fs::remove_file(&path) {
                    Ok(()) => {}
                    // already gone: it only has to show as removed
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        self.toast(id, &format!("Could not delete the file: {e}"));
                        return;
                    }
                }
                self.state.downloads[i].removed = true;
                self.state.save();
                self.push_all_pages();
            }
            "downloadRename" => {
                let Some(i) = self.find_download(v) else { return };
                let d = self.state.downloads[i].clone();
                if d.removed || d.status == "downloading" || d.status == "failed" {
                    return;
                }
                let typed = s("to");
                let Some(new) = files::new_name(&typed) else {
                    self.toast(id, "A file name cannot use \\ / : * ? \" < > | or end with a dot");
                    return;
                };
                if new == d.name {
                    return;
                }
                match files::rename(&d.folder, &d.name, new) {
                    Ok(()) => {
                        // every entry for this file gets the new name
                        for e in self.state.downloads.iter_mut() {
                            if !e.removed && e.name == d.name && files::same_folder(&e.folder, &d.folder) {
                                e.name = new.to_string();
                            }
                        }
                        self.state.save();
                        self.push_all_pages();
                        self.refresh_bubble();
                    }
                    Err(files::RenameError::Missing) => {
                        self.download_gone(v);
                        self.toast(id, "That file is not there any more");
                    }
                    Err(files::RenameError::Taken) => self.toast(id, "A file with that name is already there"),
                    Err(files::RenameError::Failed(e)) => {
                        self.toast(id, &format!("Could not rename the file. Close it if it is open. ({e})"));
                    }
                }
            }
            cmd @ ("downloadPause" | "downloadResume" | "downloadCancel") => {
                let action = match cmd {
                    "downloadPause" => "pause",
                    "downloadResume" => "resume",
                    _ => "cancel",
                };
                if !self.control_download(action, v) {
                    self.toast(id, "That did not work. You can cancel the download and start it again.");
                }
            }
            "downloadRemove" => {
                if let Some(i) = self.find_download(v) {
                    self.drop_paused(i);
                    self.state.downloads.remove(i);
                    self.state.save();
                    self.push_all_pages();
                }
            }
            "downloadsClear" => {
                for i in 0..self.state.downloads.len() {
                    self.drop_paused(i);
                }
                self.state.downloads.clear();
                self.state.save();
                self.push_all_pages();
                self.toast(id, "Download list cleared. The files are still in your folder.");
            }
            // "Change": the folder window can stay open for a long time, so it runs on a worker thread.
            "downloadDirChange" => {
                let start = download_folder(&self.state.settings.download_dir);
                let px = self.proxy.clone();
                std::thread::spawn(move || {
                    let result = dialogs::pick_folder(&start);
                    let _ = px.send_event(UserEvent::Cloud(CloudMsg::DownloadDir { page: id, result }));
                });
            }
            "downloadDirReset" => {
                self.state.settings.download_dir.clear();
                self.state.save();
                self.push_all_pages();
            }
            // "connect": the sign-in page opens in the system's web browser (Windows may ask which one the first time). This
            // is the way that has been seen to work. "connectTab": it opens in a tab of RM Browser itself instead; Microsoft
            // answered `server_error` to that on a real computer, so it is only offered as a second choice.
            "connect" | "connectTab" => {
                if let Some(p) = v["provider"].as_str().and_then(Provider::parse) {
                    let external = v["cmd"].as_str() != Some("connectTab");
                    self.toast(
                        id,
                        if external {
                            "Finish signing in in your browser window"
                        } else {
                            "Sign in in the new tab. It closes by itself when you are done."
                        },
                    );
                    let px = self.proxy.clone();
                    self.spawn_cloud(id, move || {
                        let show = move |u: String| -> Result<(), String> {
                            if external {
                                open::that(&u).map_err(|e| format!("Could not open your browser: {e}"))
                            } else {
                                let _ = px.send_event(UserEvent::SignInTab(u));
                                Ok(())
                            }
                        };
                        let run = || -> Result<CloudMsg, String> {
                            let login = oauth::sign_in(p, show)?;
                            let rt = login
                                .tokens
                                .refresh_token
                                .ok_or_else(|| "The account did not allow offline access".to_string())?;
                            oauth::store_refresh(p, &rt)?;
                            Ok(CloudMsg::SignedIn { page: id, provider: p, account: login.account })
                        };
                        Ok(run().unwrap_or_else(|error| CloudMsg::SignInFailed { page: id, error }))
                    });
                }
            }
            // "Cancel" while waiting for the sign-in: close its tab.
            "signInCancel" => self.finish_sign_in(id),
            "disconnect" => {
                if let Some(p) = self.provider() {
                    oauth::forget(p);
                }
                self.state.backup.provider = None;
                self.state.backup.account = None;
                self.state.save();
                self.push_chrome();
                self.push_all_pages();
                self.toast(id, "Disconnected. Your backups stay in the account.");
            }
            "bkPassword" => match self.set_backup_password(&s("password")) {
                Ok(()) => {
                    self.push_all_pages();
                    self.send_page(id, json!({ "type": "bkPasswordSet" }));
                }
                Err(e) => self.send_page(id, json!({ "type": "bkPasswordError", "msg": e })),
            },
            "restoreSecrets" => self.restore_secrets(id, &s("password"), v["skip"].as_bool() == Some(true)),
            "restoreCancel" => self.pending_restore = None,
            // a settings page that was opened or reloaded while a backup waits for its password
            "restorePending" => {
                let mut ask = None;
                if let Some((page, payload)) = self.pending_restore.as_mut() {
                    *page = id;
                    ask = Some(json!({ "type": "needPassword", "from": payload.device_name }));
                }
                if let Some(msg) = ask {
                    self.send_page(id, msg);
                }
            }
            "backupNow" => match self.provider() {
                Some(p) => {
                    let payload = match self.make_payload() {
                        Ok(payload) => payload,
                        Err(e) => return self.send_page(id, json!({ "type": "error", "msg": e })),
                    };
                    self.toast(id, "Backing up...");
                    self.spawn_cloud(id, move || {
                        cloud::upload(p, &payload)?;
                        Ok(CloudMsg::BackedUp { page: id })
                    });
                }
                None => self.toast(id, "Connect an account first."),
            },
            "listBackups" => {
                if let Some(p) = self.provider() {
                    self.spawn_cloud(id, move || Ok(CloudMsg::Backups { page: id, list: cloud::list(p)? }));
                }
            }
            "restore" => {
                if let Some(p) = self.provider() {
                    let backup_id = s("backupId");
                    self.spawn_cloud(id, move || {
                        let payload = cloud::download(p, &backup_id)?;
                        Ok(CloudMsg::Restored { page: id, payload })
                    });
                }
            }
            "deleteBackup" => {
                if let Some(p) = self.provider() {
                    let device = self.state.device_id.clone();
                    self.spawn_cloud(id, move || {
                        cloud::delete_device(p, &device)?;
                        Ok(CloudMsg::Deleted { page: id })
                    });
                }
            }
            _ => {}
        }
    }

    fn on_cloud(&mut self, m: CloudMsg) {
        match m {
            CloudMsg::Translated { tab, run, id, out } => {
                let Some(t) = self.tabs.iter().find(|t| t.id == tab) else { return };
                if t.tr.run != run || !matches!(t.tr.phase, translate::Phase::Working | translate::Phase::Done) {
                    return;
                }
                let list = serde_json::to_string(&out).unwrap_or_else(|_| "[]".to_string());
                let _ = t.view.evaluate_script(&format!("window.__rmTr&&window.__rmTr.done({run},{id},{list})"));
            }
            CloudMsg::TranslateFailed { tab, run, error } => self.tr_fail(tab, run, &error),
            CloudMsg::SignedIn { page, provider, account } => {
                self.finish_sign_in(page);
                self.state.backup.provider = Some(provider.name().to_string());
                self.state.backup.account = Some(account);
                self.state.save();
                self.push_chrome();
                self.push_all_pages();
                self.send_page(page, json!({ "type": "signedIn" }));
            }
            CloudMsg::BackedUp { page } => {
                self.state.backup.last_backup = Some(now_human());
                self.state.save();
                self.push_all_pages();
                self.toast(page, "Backup finished");
            }
            CloudMsg::Backups { page, list } => {
                self.send_page(page, json!({ "type": "backups", "list": list }));
            }
            CloudMsg::Restored { page, payload } => {
                if payload.secrets.is_some() {
                    let from = payload.device_name.clone();
                    self.pending_restore = Some((page, payload));
                    self.send_page(page, json!({ "type": "needPassword", "from": from }));
                } else {
                    self.pending_restore = None;
                    self.apply_backup(page, payload, None);
                }
            }
            CloudMsg::Deleted { page } => {
                self.state.backup.last_backup = None;
                self.state.save();
                self.push_all_pages();
                self.toast(page, "This device's backup was deleted");
            }
            CloudMsg::SignInFailed { page, error } => {
                self.finish_sign_in(page);
                self.send_page(page, json!({ "type": "error", "msg": error }));
            }
            CloudMsg::Failed { page, error } => {
                self.send_page(page, json!({ "type": "error", "msg": error }));
            }
            CloudMsg::DefaultBrowser { page: _, status, msg } => {
                self.default_checking = false;
                let became =
                    status == defaultbrowser::Status::Yes && self.default_status == Some(defaultbrowser::Status::No);
                self.default_status = Some(status);
                if msg.is_some() {
                    self.default_msg = msg;
                } else if status == defaultbrowser::Status::Yes {
                    self.default_msg = None;
                }
                self.push_all_pages();
                // its section leaves Settings at this moment, so say why
                if became {
                    let page = self.active;
                    self.toast(page, "RM Browser is now your default browser");
                }
            }
            CloudMsg::DownloadDir { page, result } => match result {
                Ok(Some(dir)) => {
                    let chosen = crate::state::clean_download_dir(&dir.to_string_lossy());
                    if chosen.is_empty() {
                        self.toast(page, "That is not a folder RM Browser can use");
                        return;
                    }
                    // The system Downloads folder is stored as "no choice", so it keeps following the system.
                    let is_system = dirs::download_dir().map_or(false, |d| d == dir);
                    self.state.settings.download_dir = if is_system { String::new() } else { chosen };
                    self.state.save();
                    self.push_all_pages();
                    self.toast(page, "Downloads will be saved in this folder");
                }
                // The window was closed without choosing: nothing changes.
                Ok(None) => {}
                Err(e) => self.toast(page, &format!("Could not open the folder window: {e}")),
            },
        }
    }
}

/// The selected text in what ask::SCRIPT answered.
fn selected(answer: &str) -> String {
    let v: Value = serde_json::from_str(answer).unwrap_or(Value::Null);
    v["s"].as_str().unwrap_or("").trim().to_string()
}

/// Puts text on the clipboard.
#[cfg(target_os = "linux")]
fn set_clipboard(text: &str) -> bool {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(text);
    true
}
#[cfg(not(target_os = "linux"))]
fn set_clipboard(text: &str) -> bool {
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{display, internal, is_internal, pdf_origin, serve_pdf, sign_in_popup, web_host};

    /// The PDF editor is one of the browser's pages, but on an origin apart from the one that holds the secret.
    #[test]
    fn pdf_editor_has_its_own_address() {
        let page = internal("pdf");
        assert!(is_internal(&page));
        assert_eq!(display(&page), "about:pdf");
        assert_eq!(web_host(&page), None);
        assert!(!page.starts_with(&internal("")));
        assert!(!is_internal(&format!("{}.example.com/pdf", pdf_origin())));
        let get = |path: &str| {
            let uri = format!("{}{path}", pdf_origin());
            serve_pdf(&wry::http::Request::builder().uri(uri).body(Vec::new()).unwrap())
        };
        for path in
            ["/pdf", "/pdf/editor.mjs", "/pdf/lines.mjs", "/pdf/strip.mjs", "/pdf/text.mjs", "/pdf/pictures.mjs", "/pdf/pdf.worker.min.mjs", "/pdf/i18n.js"]
        {
            let answer = get(path);
            assert_eq!(answer.status(), 200, "{path}");
            let policy = answer.headers()["Content-Security-Policy"].to_str().unwrap();
            assert!(policy.contains("connect-src 'self'") && policy.contains("script-src 'self';"), "{path}");
        }
        assert_eq!(get("/settings").status(), 404);
        // a file of this computer is given out by its token only, and shows its path in the address bar
        let path = std::env::temp_dir().join(format!("rm editor {:x}.pdf", rand::random::<u64>()));
        std::fs::write(&path, b"%PDF-1.7 test").unwrap();
        let address = super::pdf_address(&path);
        let token = crate::pdffile::token_of(&address).unwrap();
        assert_eq!(display(&address), path.display().to_string());
        let answer = get(&format!("/pdf/file?t={token}"));
        assert_eq!((answer.status().as_u16(), &answer.body()[..]), (200, &b"%PDF-1.7 test"[..]));
        assert_eq!(get("/pdf/file?t=0").status(), 404);
        assert_eq!(get("/pdf/file").status(), 404);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn sign_in_windows_stay_windows() {
        let page = "https://claude.ai/login";
        assert!(sign_in_popup("https://accounts.google.com/o/oauth2/v2/auth?x=1", page));
        assert!(sign_in_popup("https://appleid.apple.com/auth/authorize", page));
        assert!(sign_in_popup("https://github.com/login/oauth/authorize", page));
        assert!(sign_in_popup("about:blank", page));
        assert!(!sign_in_popup("about:blank", "https://ads.example/"));
        assert!(!sign_in_popup("https://example.com/?next=accounts.google.com", page));
        assert!(!sign_in_popup("http://accounts.google.com/", page));
        assert!(!sign_in_popup("https://github.com/rafikuddin", page));
    }
}
