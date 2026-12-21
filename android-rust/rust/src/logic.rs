//! What the Rust phone app does with the messages of the web view: the bar that is drawn into every page, the browser's
//! own pages (settings, history, bookmarks, ...) and the page-load events.
//!
//! Nothing here knows about Android. The web view is reached through the small `Host` trait, so all of it is checked on a
//! normal computer (see the tests at the bottom of this file).

use crate::rules::{self, Tabs};
use crate::state::{self, Bookmark, State};
use crate::translate;
use serde_json::Value;

/// What the app needs from the web view.
pub trait Host {
    /// Runs a script in the page that is shown.
    fn eval(&self, js: &str);
    /// Loads an address in the web view.
    fn load(&self, url: &str);
}

/// The messages of the bar. Only these are accepted from a web page, and only with the secret of this run.
const BAR_CMDS: [&str; 10] =
    ["barInit", "editor", "go", "newTab", "tab", "closeTab", "closeAll", "toggleBookmark", "openPage", "page"];

/// Messages of the browser's own pages that the page sends by itself (nobody pressed anything), so they get no answer.
const QUIET: [&str; 4] = ["vaultOpen", "defaultCheck", "listBackups", "proxyCheck"];

/// The sign-in pages of Microsoft. The add-ons never run on them (the same list as the other versions): a blocker must not
/// be able to break a sign-in or hide its consent screen.
const AUTH_HOSTS: [&str; 4] =
    ["login.microsoftonline.com", "login.live.com", "account.live.com", "login.microsoft.com"];

/// Settings that this version does not do anything with yet. They are not saved, and the pages show them switched off.
const NOT_YET: [&str; 8] = [
    "use_translate",
    "offer_save_passwords",
    "autofill_passwords",
    "autofill_addresses",
    "ask_download_location",
    "show_downloads_done",
    "cookies_3p",
    "suggest_search",
];

const NOT_YET_MSG: &str = "That is not in the Rust version of RM Browser yet.";

pub struct App<H: Host> {
    host: H,
    state: State,
    tabs: Tabs,
    token: String,
    loading: bool,
    /// After a load was asked for, until the web view says it started: the page that was shown before may still report
    /// that it finished, which must not be taken for the new page.
    awaiting: bool,
    /// The address the web view shows (or was asked to show).
    shown: String,
    old_url: String,
    target: String,
    /// After a switch to another tab: the address that is loading and where to scroll it to when it has finished.
    restore: Option<(String, u32)>,
}

/// A web address (the browser's own pages are http://app.localhost, so `loadable` alone would take them for one).
fn web(url: &str) -> bool {
    rules::loadable(url) && !rules::is_internal(url)
}

/// Scrolls the page to `y`, trying again for a few seconds while it is still too short (pictures and text arrive late),
/// and stopping as soon as the person touches the page.
fn scroll_script(y: u32) -> String {
    format!(
        "(function(y){{var n=0,s=0;window.addEventListener('touchstart',function(){{s=1}},{{once:true,passive:true}});\
         (function t(){{if(s)return;window.scrollTo(0,y);if(Math.abs((window.pageYOffset||0)-y)>2&&++n<25)setTimeout(t,120)}})()}})({y})"
    )
}

fn str_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

impl<H: Host> App<H> {
    /// `token` is the secret of this run: the bar's script has it, web pages do not.
    pub fn new(host: H, state: State, token: &str) -> App<H> {
        let mut urls = state.restore_tabs.clone();
        let marker = urls.last().and_then(|l| l.strip_prefix("active:")).and_then(|n| n.parse::<usize>().ok());
        if urls.last().map(|l| l.starts_with("active:")).unwrap_or(false) {
            urls.pop();
        }
        let tabs = Tabs::restore(&urls, marker.unwrap_or(0));
        let first = tabs.active().url.clone();
        App {
            host,
            state,
            tabs,
            token: token.to_string(),
            loading: true,
            awaiting: false,
            shown: first.clone(),
            old_url: String::new(),
            target: first,
            restore: None,
        }
    }

    /// The address the web view starts with.
    pub fn start_url(&self) -> String {
        self.tabs.active().url.clone()
    }

    // ------------------------------------------------------------ what the web view reports

    /// A message from a page. `from` is the address of the page that sent it.
    pub fn on_ipc(&mut self, from: &str, body: &str) {
        let v: Value = match serde_json::from_str(body) {
            Ok(v) => v,
            Err(_) => return,
        };
        let cmd = str_of(&v, "cmd");
        let has_secret = v["tok"].as_str() == Some(self.token.as_str());
        if has_secret && BAR_CMDS.contains(&cmd.as_str()) {
            self.on_bar(&cmd, &v);
        } else if rules::is_internal(from) {
            self.on_page(&cmd, &v);
        }
        // anything else is a web page talking to the browser: ignored
    }

    /// The web view started or finished loading a page.
    pub fn on_page_load(&mut self, started: bool, url: &str) {
        if started {
            self.awaiting = false;
        } else if self.awaiting {
            if url == self.old_url && url != self.target {
                return; // the page that was left finished late
            }
            self.awaiting = false;
        }
        let id = self.tabs.active_id();
        self.shown = url.to_string();
        if rules::loadable(url) || rules::is_internal(url) {
            self.tabs.set_url(id, url);
        }
        self.loading = started;
        if !started {
            self.record_history(url);
            if let Some((u, y)) = self.restore.clone() {
                if u == url {
                    self.restore = None;
                    self.host.eval(&scroll_script(y));
                }
            }
        }
        // The start-up script of the web view cannot be changed after it is made, so the add-ons get the switches as
        // they are now each time a web page starts and when it has finished.
        if web(url) {
            self.push_addons();
        }
        self.push_bar();
        self.persist();
    }

    /// The add-on switches as the script of the add-ons reads them (`ui/addons.js` in its "live" mode).
    pub fn addon_cfg(&self) -> String {
        let s = &self.state.settings;
        let off: Vec<String> =
            s.addon_off_sites.iter().map(String::as_str).chain(AUTH_HOSTS).map(rules::json_string).collect();
        format!(
            "{{\"live\":true,\"ads\":{},\"trk\":{},\"pop\":{},\"cookies\":{},\"dark\":{},\"zoom\":{},\"off\":[{}]}}",
            s.block_ads,
            s.block_trackers,
            s.block_popups,
            s.hide_cookie_popups,
            s.dark_pages,
            s.page_zoom,
            off.join(",")
        )
    }

    /// Sends the switches to the web page that is shown (the pages of the browser itself have no add-ons).
    fn push_addons(&self) {
        self.host.eval(&format!("window.__rmCfg&&window.__rmCfg({})", self.addon_cfg()));
    }

    /// The page told its title.
    pub fn on_title(&mut self, title: &str) {
        let title = title.trim();
        if title.is_empty() {
            return;
        }
        let id = self.tabs.active_id();
        self.tabs.set_title(id, title);
        self.fix_history_title(title);
        self.push_bar();
    }

    // ------------------------------------------------------------ the bar

    fn on_bar(&mut self, cmd: &str, v: &Value) {
        let id = v["id"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        match cmd {
            "barInit" => {
                let title = str_of(v, "title");
                if !title.is_empty() && str_of(v, "url") == self.tabs.active().url {
                    self.on_title(&title);
                } else {
                    self.push_bar();
                }
            }
            "editor" => self.push_editor(false),
            "go" => {
                let text = str_of(v, "text");
                let engine = self.state.settings.engine.clone();
                let url = if v["search"].as_bool().unwrap_or(false) {
                    rules::search_url(&text, &engine)
                } else {
                    rules::resolve(&text, &engine, self.state.settings.https_only)
                };
                if let Some(u) = url {
                    self.navigate(&u);
                }
            }
            "newTab" => {
                self.remember_scroll(v);
                self.new_tab();
            }
            "tab" => {
                if id == self.tabs.active_id() {
                    self.push_bar();
                } else {
                    self.remember_scroll(v);
                    if self.tabs.activate(id) {
                        let t = self.tabs.active().clone();
                        self.begin_load(&t.url);
                        if web(&t.url) && t.scroll > 0 {
                            self.restore = Some((t.url, t.scroll));
                        }
                    }
                }
            }
            "closeTab" => {
                let was_active = id == self.tabs.active_id();
                if self.tabs.close(id).is_some() {
                    if was_active {
                        let u = self.tabs.active().url.clone();
                        self.begin_load(&u);
                    } else {
                        self.push_bar();
                        self.persist();
                    }
                }
            }
            "closeAll" => {
                self.tabs.close_all();
                let u = self.tabs.active().url.clone();
                self.begin_load(&u);
            }
            "toggleBookmark" => self.toggle_bookmark(),
            "openPage" => {
                let page = str_of(v, "page");
                self.navigate(&rules::internal(&page));
            }
            "page" => {
                // a page that changes its address without loading (single-page sites)
                let url = str_of(v, "url");
                if rules::loadable(&url) || rules::is_internal(&url) {
                    let a = self.tabs.active_id();
                    self.tabs.set_url(a, &url);
                    self.push_bar();
                    self.persist();
                }
            }
            _ => {}
        }
    }

    /// The bar says how far down the page is when the person goes to another tab: kept for when they come back.
    fn remember_scroll(&mut self, v: &Value) {
        if web(&self.shown) {
            let y = v["y"].as_u64().unwrap_or(0).min(u64::from(rules::MAX_SCROLL));
            let id = self.tabs.active_id();
            self.tabs.set_scroll(id, y as u32);
        }
    }

    fn new_tab(&mut self) {
        match self.tabs.open(&rules::internal("newtab")) {
            Some(_) => {
                let u = self.tabs.active().url.clone();
                self.begin_load(&u);
            }
            None => self.toast("There are too many tabs open. Close one first."),
        }
    }

    fn toggle_bookmark(&mut self) {
        let tab = self.tabs.active().clone();
        if !web(&tab.url) {
            self.toast("This page cannot be bookmarked.");
            return;
        }
        let before = self.state.bookmarks.len();
        self.state.bookmarks.retain(|b| b.url != tab.url);
        if self.state.bookmarks.len() == before {
            let title = if tab.title.is_empty() { rules::host_of(&tab.url) } else { tab.title.clone() };
            self.state.bookmarks.push(Bookmark { title, url: tab.url.clone() });
            self.toast("Bookmark added");
        } else {
            self.toast("Bookmark removed");
        }
        self.state.save();
        self.push_bar();
    }

    // ------------------------------------------------------------ loading

    fn navigate(&mut self, url: &str) {
        if !(rules::loadable(url) || rules::is_internal(url)) {
            self.toast("That address cannot be opened here.");
            return;
        }
        let id = self.tabs.active_id();
        self.tabs.set_url(id, url);
        self.begin_load(url);
    }

    fn begin_load(&mut self, url: &str) {
        self.restore = None;
        self.old_url = std::mem::replace(&mut self.shown, url.to_string());
        if self.old_url == url {
            // the same address again (a reload): the page that was shown before is not another page
            self.old_url = String::new();
        }
        self.awaiting = true;
        self.loading = true;
        self.target = url.to_string();
        self.host.load(url);
        self.push_bar();
        self.persist();
    }

    fn record_history(&mut self, url: &str) {
        if !web(url) {
            return;
        }
        let tab = self.tabs.active();
        let title = if tab.title.is_empty() { rules::host_of(url) } else { tab.title.clone() };
        self.state.push_history(url, &title);
        self.state.save();
    }

    fn fix_history_title(&mut self, title: &str) {
        let url = self.tabs.active().url.clone();
        let mut changed = false;
        if let Some(h) = self.state.history.first_mut() {
            if h.url == url && h.title != title {
                h.title = title.to_string();
                changed = true;
            }
        }
        if changed {
            self.state.save();
        }
    }

    /// Remembers the open tabs for the next start (the last entry says which one was active).
    fn persist(&mut self) {
        let (mut urls, active) = self.tabs.snapshot();
        urls.push(format!("active:{active}"));
        if urls != self.state.restore_tabs {
            self.state.restore_tabs = urls;
            self.state.save();
        }
    }

    // ------------------------------------------------------------ answers

    fn send_bar(&self, msg: &str) {
        let short: String = self.token.chars().take(16).collect();
        let key = rules::json_string(&format!("__rm{short}"));
        self.host.eval(&format!("window[{key}]&&window[{key}]({msg})"));
    }

    fn push_bar(&self) {
        let t = self.tabs.active();
        let bookmarked = self.state.bookmarks.iter().any(|b| b.url == t.url);
        let msg = format!(
            "{{\"type\":\"bar\",\"url\":{},\"display\":{},\"title\":{},\"loading\":{},\"bookmarked\":{},\"theme\":{},\"tabs\":{}}}",
            rules::json_string(&t.url),
            rules::json_string(&rules::display(&t.url)),
            rules::json_string(&t.title),
            self.loading,
            bookmarked,
            rules::json_string(&self.state.settings.theme),
            self.tabs.json()
        );
        self.send_bar(&msg);
    }

    /// The list under the address box: recent searches, and the sites the typed words are matched against.
    fn push_editor(&self, open: bool) {
        let recents = rules::recent_searches(self.state.history.iter().map(|h| h.url.as_str()), 8);
        let mut rows: Vec<(String, String, bool)> = vec![];
        for b in &self.state.bookmarks {
            rows.push((b.title.clone(), b.url.clone(), true));
        }
        for h in &self.state.history {
            if !rows.iter().any(|r| r.1 == h.url) {
                rows.push((h.title.clone(), h.url.clone(), false));
            }
            if rows.len() >= 300 {
                break;
            }
        }
        rows.truncate(300);
        let recents_json: Vec<String> = recents.iter().map(|r| rules::json_string(r)).collect();
        let pages_json: Vec<String> = rows
            .iter()
            .map(|r| format!("{{\"t\":{},\"u\":{},\"b\":{}}}", rules::json_string(&r.0), rules::json_string(&r.1), r.2))
            .collect();
        let msg = format!(
            "{{\"type\":\"editor\",\"open\":{},\"recents\":[{}],\"pages\":[{}]}}",
            open,
            recents_json.join(","),
            pages_json.join(",")
        );
        self.send_bar(&msg);
    }

    fn toast(&self, text: &str) {
        let msg = format!("{{\"type\":\"toast\",\"msg\":{}}}", rules::json_string(text));
        self.send_bar(&msg);
    }

    /// What the browser's own pages show. Things this version cannot do are shown as off or as not available.
    fn state_json(&self) -> String {
        let mut st = self.state.clone();
        {
            let s = &mut st.settings;
            s.use_translate = false;
            s.suggest_search = false;
            s.offer_save_passwords = false;
            s.autofill_passwords = false;
            s.autofill_addresses = false;
            s.proxy_on = false;
        }
        let base = serde_json::to_string(&st).unwrap_or_else(|_| "{}".to_string());
        let head = base.trim_end().strip_suffix('}').unwrap_or("{").to_string();
        let sep = if head.trim_end().ends_with('{') { "" } else { "," };
        let mut out = head;
        out.push_str(sep);
        out.push_str("\"proxy\":{\"active\":false,\"fellBack\":false,\"restart\":false},");
        out.push_str("\"pw\":{\"ready\":false,\"err\":");
        out.push_str(&rules::json_string("Saved passwords are not in the Rust version of RM Browser yet."));
        out.push_str(",\"logins\":[],\"never\":[],\"addresses\":[]}}");
        out
    }

    fn push_state(&self) {
        let update = format!(
            "{{\"version\":{},\"build\":{},\"arch\":{},\"enabled\":false,\"self\":false,\"info\":{{}}}}",
            rules::json_string(env!("CARGO_PKG_VERSION")),
            // the number of the GitHub build, when it was built there
            option_env!("RM_BUILD").and_then(|b| b.trim().parse::<u32>().ok()).unwrap_or(0),
            rules::json_string(std::env::consts::ARCH)
        );
        let msg =
            format!("{{\"type\":\"state\",\"state\":{},\"os\":\"android\",\"update\":{}}}", self.state_json(), update);
        self.host.eval(&format!("window.__recv&&window.__recv({msg})"));
    }

    // ------------------------------------------------------------ the browser's own pages

    fn on_page(&mut self, cmd: &str, v: &Value) {
        match cmd {
            "" => {}
            "getState" => self.push_state(),
            "focusBar" => self.push_editor(true),
            "search" | "openUrl" => {
                let text = str_of(v, "text");
                let engine = self.state.settings.engine.clone();
                if let Some(u) = rules::resolve(&text, &engine, self.state.settings.https_only) {
                    self.navigate(&u);
                }
            }
            "startFresh" => self.navigate(&rules::internal("newtab")),
            "setSetting" => self.set_setting(v),
            "langAdd" | "langRemove" | "langMove" | "trAdd" | "trRemove" | "trTarget" => {
                let code = str_of(v, "code");
                let list = str_of(v, "list");
                {
                    let st = &mut self.state.settings;
                    match cmd {
                        "langAdd" => {
                            translate::add_language(&mut st.languages, &code);
                        }
                        "langRemove" => {
                            translate::remove_language(&mut st.languages, &code);
                        }
                        "langMove" => {
                            translate::move_language(&mut st.languages, &code, &str_of(v, "how"));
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
                }
                self.state.save();
                self.push_state();
            }
            "clearHistory" => {
                self.state.history.clear();
                self.state.save();
                self.push_state();
                self.toast("Browsing history cleared");
            }
            "addonSite" => {
                let raw = str_of(v, "host").trim().to_string();
                let host = if raw.contains("://") { rules::host_of(&raw) } else { raw };
                match state::clean_site(&host) {
                    Some(h) => {
                        let off = v["off"].as_bool().unwrap_or(true);
                        let list = &mut self.state.settings.addon_off_sites;
                        list.retain(|x| *x != h);
                        if off {
                            list.push(h);
                        }
                        list.truncate(200);
                        self.state.save();
                        self.push_state();
                    }
                    None => self.toast("That is not a site address. Try something like example.com"),
                }
            }
            "removeBookmark" => {
                let url = str_of(v, "url");
                self.state.bookmarks.retain(|b| b.url != url);
                self.state.save();
                self.push_state();
                self.push_bar();
            }
            c if QUIET.contains(&c) => {}
            _ => self.toast(NOT_YET_MSG),
        }
    }

    fn set_setting(&mut self, v: &Value) {
        let key = str_of(v, "key");
        let text = str_of(v, "value");
        let flag = v["value"].as_bool().unwrap_or(false);
        if NOT_YET.contains(&key.as_str()) {
            self.toast(NOT_YET_MSG);
            self.push_state();
            return;
        }
        {
            let st = &mut self.state.settings;
            match key.as_str() {
                "theme" if ["System", "Light", "Dark"].contains(&text.as_str()) => st.theme = text,
                "engine" if ["Google", "DuckDuckGo", "Bing", "Ecosia"].contains(&text.as_str()) => st.engine = text,
                "bookmarks_bar" if ["always", "newtab", "never"].contains(&text.as_str()) => st.bookmarks_bar = text,
                "https_only" => st.https_only = flag,
                "block_trackers" => st.block_trackers = flag,
                "block_ads" => st.block_ads = flag,
                "block_popups" => st.block_popups = flag,
                "hide_cookie_popups" => st.hide_cookie_popups = flag,
                "dark_pages" => st.dark_pages = flag,
                "page_zoom" => st.page_zoom = text.trim().parse::<u32>().unwrap_or(100).clamp(25, 300),
                "show_home" => st.show_home = flag,
                "home_url" => st.home_url = text.trim().to_string(),
                "show_sync_button" => st.show_sync_button = flag,
                "show_tab_search" => st.show_tab_search = flag,
                "vertical_tabs" => st.vertical_tabs = flag,
                "ctrl_tab_recent" => st.ctrl_tab_recent = flag,
                "hover_cards" => st.hover_cards = flag,
                "spell_check" => st.spell_check = flag,
                _ => {}
            }
        }
        self.state.save();
        self.push_state();
        self.push_bar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone, Default)]
    struct Log {
        evals: Rc<RefCell<Vec<String>>>,
        loads: Rc<RefCell<Vec<String>>>,
    }

    impl Host for Log {
        fn eval(&self, js: &str) {
            self.evals.borrow_mut().push(js.to_string());
        }
        fn load(&self, url: &str) {
            self.loads.borrow_mut().push(url.to_string());
        }
    }

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";
    const PAGE: &str = "http://app.localhost/settings";
    const WEB: &str = "https://example.com/a";

    fn app() -> (App<Log>, Log) {
        // every test uses its own data folder, so nothing is read from or written to the real one
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let dir =
            std::env::temp_dir().join(format!("rmphone-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::create_dir_all(&dir);
        std::env::set_var("XDG_DATA_HOME", &dir);
        let log = Log::default();
        let app = App::new(log.clone(), State::default(), TOKEN);
        (app, log)
    }

    fn bar(cmd: &str, extra: &str) -> String {
        format!("{{\"cmd\":\"{cmd}\",\"tok\":\"{TOKEN}\"{extra}}}")
    }

    fn last_eval(log: &Log) -> String {
        log.evals.borrow().last().cloned().unwrap_or_default()
    }

    fn evals(log: &Log) -> usize {
        log.evals.borrow().len()
    }

    #[test]
    fn starts_on_the_new_tab_page() {
        let (app, _) = app();
        assert_eq!(app.start_url(), "http://app.localhost/newtab");
    }

    #[test]
    fn web_pages_cannot_talk_to_the_browser() {
        let (mut app, log) = app();
        // no secret
        app.on_ipc(WEB, "{\"cmd\":\"newTab\"}");
        app.on_ipc(WEB, "{\"cmd\":\"clearHistory\"}");
        app.on_ipc(WEB, "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}");
        // a wrong secret
        app.on_ipc(WEB, "{\"cmd\":\"newTab\",\"tok\":\"nope\"}");
        // another site whose address only begins like the browser's own
        app.on_ipc(
            "http://app.localhost.evil.com/settings",
            "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}",
        );
        app.on_ipc("http://app.localhostx/settings", "{\"cmd\":\"getState\"}");
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.state.settings.theme, "System");
        assert_eq!(evals(&log), 0);
        assert!(log.loads.borrow().is_empty());
        // the secret does not make a page command out of a web page
        app.on_ipc(WEB, &bar("clearHistory", ""));
        app.on_ipc(WEB, &bar("setSetting", ",\"key\":\"theme\",\"value\":\"Dark\""));
        assert_eq!(app.state.settings.theme, "System");
        assert_eq!(evals(&log), 0);
        // junk
        app.on_ipc(PAGE, "not json");
        app.on_ipc(PAGE, "");
        app.on_ipc(PAGE, "[1,2]");
        assert_eq!(evals(&log), 0);
    }

    #[test]
    fn the_bar_works_on_any_page_with_the_secret() {
        let (mut app, log) = app();
        app.on_ipc(WEB, &bar("newTab", ""));
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
        assert!(last_eval(&log).contains("\"type\":\"bar\""));
        // answers go to a function that has the first 16 letters of the secret in its name
        assert!(last_eval(&log).starts_with("window[\"__rm0123456789abcdef\"]&&window[\"__rm0123456789abcdef\"]({"));
    }

    #[test]
    fn typing_in_the_address_box() {
        let (mut app, log) = app();
        app.on_ipc(WEB, &bar("go", ",\"text\":\"example.com/x\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/x");
        app.on_ipc(WEB, &bar("go", ",\"text\":\"http://example.org\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.org"); // https only
        app.on_ipc(WEB, &bar("go", ",\"text\":\"room heater\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.google.com/search?q=room+heater");
        app.on_ipc(WEB, &bar("go", ",\"text\":\"example.com\",\"search\":true"));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.google.com/search?q=example.com");
        // things that are not web addresses are searched for, never loaded
        let n = log.loads.borrow().len();
        app.on_ipc(WEB, &bar("go", ",\"text\":\"javascript:alert(1)\""));
        assert!(log.loads.borrow().last().unwrap().starts_with("https://www.google.com/search?q=javascript"));
        assert_eq!(log.loads.borrow().len(), n + 1);
        app.on_ipc(WEB, &bar("go", ",\"text\":\"   \""));
        assert_eq!(log.loads.borrow().len(), n + 1);
        app.on_ipc(WEB, &bar("go", ",\"text\":\"about:settings\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/settings");
    }

    #[test]
    fn tabs_open_switch_and_close() {
        let (mut app, log) = app();
        app.on_ipc(WEB, &bar("go", ",\"text\":\"example.com\""));
        app.on_page_load(true, "https://example.com/");
        app.on_page_load(false, "https://example.com/");
        app.on_ipc(WEB, &bar("newTab", ""));
        assert_eq!(app.tabs.len(), 2);
        let first = app.tabs.list()[0].id;
        let second = app.tabs.list()[1].id;
        assert_eq!(app.tabs.active_id(), second);
        // back to the first tab: its address is loaded again
        app.on_ipc(WEB, &bar("tab", &format!(",\"id\":{first}")));
        assert_eq!(app.tabs.active_id(), first);
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/");
        // the tab that is shown again is not loaded again
        let n = log.loads.borrow().len();
        app.on_ipc(WEB, &bar("tab", &format!(",\"id\":{first}")));
        assert_eq!(log.loads.borrow().len(), n);
        // a tab that is not there
        app.on_ipc(WEB, &bar("tab", ",\"id\":999"));
        app.on_ipc(WEB, &bar("closeTab", ",\"id\":999"));
        assert_eq!(app.tabs.len(), 2);
        // closing a tab that is not shown loads nothing
        app.on_ipc(WEB, &bar("closeTab", &format!(",\"id\":{second}")));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(log.loads.borrow().len(), n);
        // closing the last one leaves a new tab page
        app.on_ipc(WEB, &bar("closeTab", &format!(",\"id\":{first}")));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
        app.on_ipc(WEB, &bar("newTab", ""));
        app.on_ipc(WEB, &bar("newTab", ""));
        app.on_ipc(WEB, &bar("closeAll", ""));
        assert_eq!(app.tabs.len(), 1);
    }

    #[test]
    fn too_many_tabs() {
        let (mut app, log) = app();
        for _ in 0..rules::MAX_TABS + 3 {
            app.on_ipc(WEB, &bar("newTab", ""));
        }
        assert_eq!(app.tabs.len(), rules::MAX_TABS);
        assert!(last_eval(&log).contains("too many tabs"));
    }

    #[test]
    fn history_is_written_when_a_page_has_loaded() {
        let (mut app, _) = app();
        app.on_ipc(WEB, &bar("go", ",\"text\":\"example.com/a\""));
        app.on_page_load(true, "https://example.com/a");
        assert!(app.state.history.is_empty());
        app.on_page_load(false, "https://example.com/a");
        assert_eq!(app.state.history.len(), 1);
        assert_eq!(app.state.history[0].url, "https://example.com/a");
        assert_eq!(app.state.history[0].title, "example.com");
        // the title that comes later is put on the entry
        app.on_title("Example A");
        assert_eq!(app.state.history[0].title, "Example A");
        // the same page again is not written twice
        app.on_page_load(false, "https://example.com/a");
        assert_eq!(app.state.history.len(), 1);
        // the browser's own pages are not history
        app.on_ipc(WEB, &bar("openPage", ",\"page\":\"settings\""));
        app.on_page_load(false, "http://app.localhost/settings");
        assert_eq!(app.state.history.len(), 1);
        // nothing but web addresses
        app.on_page_load(false, "about:blank");
        assert_eq!(app.state.history.len(), 1);
    }

    #[test]
    fn a_late_report_of_the_old_page_is_not_taken_for_the_new_one() {
        let (mut app, _) = app();
        app.on_page_load(false, "https://old.example/");
        app.on_ipc(WEB, &bar("go", ",\"text\":\"new.example\""));
        // the old page says it has finished, before the new one has started
        app.on_page_load(false, "https://old.example/");
        assert_eq!(app.tabs.active().url, "https://new.example");
        app.on_page_load(true, "https://new.example/");
        app.on_page_load(false, "https://new.example/");
        assert_eq!(app.tabs.active().url, "https://new.example/");
        // reloading the same page still ends
        app.on_ipc(WEB, &bar("go", ",\"text\":\"https://new.example/\""));
        app.on_page_load(false, "https://new.example/");
        assert!(!app.loading);
    }

    #[test]
    fn bookmarks() {
        let (mut app, log) = app();
        app.on_page_load(false, "https://example.com/a");
        app.on_title("Example A");
        app.on_ipc(WEB, &bar("toggleBookmark", ""));
        assert_eq!(app.state.bookmarks.len(), 1);
        assert_eq!(app.state.bookmarks[0].title, "Example A");
        assert!(last_eval(&log).contains("\"bookmarked\":true"));
        app.on_ipc(WEB, &bar("toggleBookmark", ""));
        assert!(app.state.bookmarks.is_empty());
        assert!(last_eval(&log).contains("\"bookmarked\":false"));
        // the browser's own pages are not bookmarked
        app.on_ipc(WEB, &bar("openPage", ",\"page\":\"help\""));
        app.on_ipc(WEB, &bar("toggleBookmark", ""));
        assert!(app.state.bookmarks.is_empty());
        // the bookmarks page removes one
        app.state.bookmarks.push(Bookmark { title: "x".into(), url: "https://x.example/".into() });
        app.on_ipc(PAGE, "{\"cmd\":\"removeBookmark\",\"url\":\"https://x.example/\"}");
        assert!(app.state.bookmarks.is_empty());
    }

    #[test]
    fn the_editor_list_has_recent_searches_and_pages() {
        let (mut app, log) = app();
        app.state.push_history("https://www.google.com/search?q=room+heater", "room heater - Google Search");
        app.state.push_history("https://example.com/news", "Example news");
        app.state.bookmarks.push(Bookmark { title: "Mine".into(), url: "https://mine.example/".into() });
        app.on_ipc(PAGE, "{\"cmd\":\"focusBar\"}");
        let e = last_eval(&log);
        assert!(e.contains("\"type\":\"editor\",\"open\":true"));
        assert!(e.contains("\"recents\":[\"room heater\"]"));
        assert!(e.contains("{\"t\":\"Mine\",\"u\":\"https://mine.example/\",\"b\":true}"));
        assert!(e.contains("\"u\":\"https://example.com/news\",\"b\":false"));
        app.on_ipc(WEB, &bar("editor", ""));
        assert!(last_eval(&log).contains("\"open\":false"));
    }

    #[test]
    fn pages_get_the_state_and_it_says_what_is_missing() {
        let (mut app, log) = app();
        app.on_ipc(PAGE, "{\"cmd\":\"getState\"}");
        let e = last_eval(&log);
        assert!(e.starts_with("window.__recv&&window.__recv({\"type\":\"state\",\"state\":"));
        assert!(e.contains("\"os\":\"android\""));
        assert!(e.contains("\"proxy\":{\"active\":false"));
        assert!(e.contains("\"pw\":{\"ready\":false,\"err\":\"Saved passwords are not in the Rust version"));
        assert!(e.contains("\"enabled\":false"));
        // what is not done is shown as off, even though the saved settings say on
        app.state.settings.use_translate = true;
        let shown = app.state_json();
        assert!(shown.ends_with("}}"));
        assert!(shown.contains("use_translate\":false") || shown.contains("use_translate: false"));
        // the list of search suggestions is not in this app yet either, whatever the saved setting says
        app.state.settings.suggest_search = true;
        let shown = app.state_json();
        assert!(shown.contains("suggest_search\":false") || shown.contains("suggest_search: false"));
        // what is done is shown as it is
        app.state.settings.block_ads = false;
        let shown = app.state_json();
        assert!(shown.contains("block_ads\":false") || shown.contains("block_ads: false"));
        app.state.settings.block_ads = true;
        let shown = app.state_json();
        assert!(shown.contains("block_ads\":true") || shown.contains("block_ads: true"));
    }

    #[test]
    fn settings() {
        let (mut app, log) = app();
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}");
        assert_eq!(app.state.settings.theme, "Dark");
        assert!(last_eval(&log).contains("\"theme\":\"Dark\""));
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Pink\"}");
        assert_eq!(app.state.settings.theme, "Dark");
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"engine\",\"value\":\"Bing\"}");
        assert_eq!(app.state.settings.engine, "Bing");
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"https_only\",\"value\":false}");
        assert!(!app.state.settings.https_only);
        app.on_ipc(WEB, &bar("go", ",\"text\":\"http://example.org\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://example.org");
        app.on_ipc(WEB, &bar("go", ",\"text\":\"cats\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.bing.com/search?q=cats");
        // not done yet: not saved, and the person is told
        for key in [
            "use_translate",
            "offer_save_passwords",
            "autofill_passwords",
            "cookies_3p",
            "show_downloads_done",
            "suggest_search",
        ] {
            let before = app.state.settings.use_translate;
            app.on_ipc(PAGE, &format!("{{\"cmd\":\"setSetting\",\"key\":\"{key}\",\"value\":false}}"));
            assert_eq!(app.state.settings.use_translate, before, "{key}");
        }
        app.state.settings.suggest_search = true;
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"suggest_search\",\"value\":false}");
        assert!(app.state.settings.suggest_search, "the suggestions switch is not saved by the Rust phone app yet");
        app.state.settings.use_translate = true;
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"use_translate\",\"value\":false}");
        assert!(app.state.settings.use_translate);
        let n = evals(&log);
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"use_translate\",\"value\":false}");
        assert!(log.evals.borrow()[n].contains("\"type\":\"toast\""));
        assert!(log.evals.borrow()[n].contains("That is not in the Rust version"));
        // a setting that does not exist
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"restore_tabs\",\"value\":\"x\"}");
        assert!(!app.state.restore_tabs.iter().any(|t| t == "x"));
    }

    fn set(app: &mut App<Log>, key: &str, value: &str) {
        app.on_ipc(PAGE, &format!("{{\"cmd\":\"setSetting\",\"key\":\"{key}\",\"value\":{value}}}"));
    }

    #[test]
    fn the_add_on_switches_are_done_and_saved() {
        let (mut app, _) = app();
        // the defaults of the other versions: ads, trackers and pop-ups on, cookie banners and dark pages off
        let c = app.addon_cfg();
        assert!(c.starts_with(
            "{\"live\":true,\"ads\":true,\"trk\":true,\"pop\":true,\"cookies\":false,\"dark\":false,\"zoom\":100,"
        ));
        set(&mut app, "block_ads", "false");
        set(&mut app, "block_trackers", "false");
        set(&mut app, "block_popups", "false");
        set(&mut app, "hide_cookie_popups", "true");
        set(&mut app, "dark_pages", "true");
        assert!(
            !app.state.settings.block_ads && !app.state.settings.block_trackers && !app.state.settings.block_popups
        );
        assert!(app.state.settings.hide_cookie_popups && app.state.settings.dark_pages);
        assert!(app
            .addon_cfg()
            .starts_with("{\"live\":true,\"ads\":false,\"trk\":false,\"pop\":false,\"cookies\":true,\"dark\":true,"));
        // a text value is not a switch
        set(&mut app, "block_ads", "\"true\"");
        assert!(!app.state.settings.block_ads);
        // text size
        set(&mut app, "page_zoom", "\"125\"");
        assert_eq!(app.state.settings.page_zoom, 125);
        assert!(app.addon_cfg().contains("\"zoom\":125,"));
        set(&mut app, "page_zoom", "\"9999\"");
        assert_eq!(app.state.settings.page_zoom, 300);
        set(&mut app, "page_zoom", "\"5\"");
        assert_eq!(app.state.settings.page_zoom, 25);
        set(&mut app, "page_zoom", "\"big\"");
        assert_eq!(app.state.settings.page_zoom, 100);
        // (that they are written to the file is done by State::save, which the other tests and the real build cover)
        assert!(app.state.settings.dark_pages);
    }

    #[test]
    fn web_pages_get_the_switches_when_they_start_and_finish_and_browser_pages_do_not() {
        let (mut app, log) = app();
        let n = evals(&log);
        app.on_page_load(true, "http://app.localhost/settings");
        app.on_page_load(false, "http://app.localhost/settings");
        assert!(!log.evals.borrow()[n..].iter().any(|e| e.contains("__rmCfg")));
        let cfg = |log: &Log| log.evals.borrow().iter().rev().find(|e| e.starts_with("window.__rmCfg&&")).cloned();
        app.on_page_load(true, WEB);
        let e = cfg(&log).expect("sent when the page starts");
        assert!(e.starts_with("window.__rmCfg&&window.__rmCfg({\"live\":true,\"ads\":true"));
        assert!(e.ends_with("\"login.microsoft.com\"]})"));
        set(&mut app, "block_ads", "false");
        app.on_page_load(false, WEB);
        assert!(cfg(&log).unwrap().contains("\"ads\":false"), "sent again when the page has finished");
    }

    #[test]
    fn pausing_the_add_ons_on_a_site() {
        let (mut app, log) = app();
        app.on_ipc(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"Example.com\",\"off\":true}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["example.com".to_string()]);
        // an address is cut down to the site, "www." goes, and the same site is not listed twice
        app.on_ipc(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"https://www.Example.com/a/b?c\",\"off\":true}");
        app.on_ipc(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"news.test\",\"off\":true}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["example.com".to_string(), "news.test".to_string()]);
        let c = app.addon_cfg();
        assert!(c.contains("\"off\":[\"example.com\",\"news.test\",\"login.microsoftonline.com\""));
        // the page gets the new list
        assert!(last_eval(&log).contains("\"addon_off_sites\"") || last_eval(&log).contains("addon_off_sites"));
        app.on_ipc(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"example.com\",\"off\":false}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["news.test".to_string()]);
        // not a site: nothing changes and the person is told
        for bad in ["", "a b", "exa\\\"mple.com", "user@example.com", "example.com:8080", "<script>"] {
            let n = evals(&log);
            app.on_ipc(PAGE, &format!("{{\"cmd\":\"addonSite\",\"host\":{},\"off\":true}}", rules::json_string(bad)));
            assert_eq!(app.state.settings.addon_off_sites, vec!["news.test".to_string()], "{bad:?}");
            assert!(log.evals.borrow()[n].contains("not a site address"), "{bad:?}");
        }
        // a web page cannot pause anything
        app.on_ipc(WEB, "{\"cmd\":\"addonSite\",\"host\":\"evil.test\",\"off\":true}");
        app.on_ipc("http://app.localhost.evil.com/", "{\"cmd\":\"addonSite\",\"host\":\"evil.test\",\"off\":true}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["news.test".to_string()]);
        // a name with quotes cannot break out of the script
        app.state.settings.addon_off_sites = vec!["a\"b</script>".to_string()];
        assert!(app.addon_cfg().contains("\\u003c/script>") || !app.addon_cfg().contains("</script>"));
    }

    fn scrolls(log: &Log) -> Vec<String> {
        log.evals.borrow().iter().filter(|e| e.contains("scrollTo")).cloned().collect()
    }

    #[test]
    fn a_tab_is_scrolled_back_when_it_is_opened_again() {
        let (mut app, log) = app();
        app.on_page_load(true, WEB);
        app.on_page_load(false, WEB);
        let first = app.tabs.active_id();
        // the person scrolls down, then opens a new tab: the bar tells how far down the page was
        app.on_ipc(WEB, &bar("newTab", ",\"y\":700"));
        assert_eq!(app.tabs.get(first).unwrap().scroll, 700);
        let newtab = app.tabs.active_id();
        let blank = "http://app.localhost/newtab";
        app.on_page_load(true, blank);
        app.on_page_load(false, blank);
        // leaving a page of the browser itself records nothing
        app.on_ipc(blank, &bar("tab", &format!(",\"id\":{first},\"y\":55")));
        assert_eq!(app.tabs.get(newtab).unwrap().scroll, 0);
        assert_eq!(log.loads.borrow().last().unwrap(), WEB);
        // the page has to have finished before it is scrolled
        app.on_page_load(true, WEB);
        assert!(scrolls(&log).is_empty());
        app.on_page_load(false, WEB);
        let s = scrolls(&log);
        assert_eq!(s.len(), 1);
        assert!(s[0].contains("scrollTo(0,y)") && s[0].ends_with("})(700)"), "{}", s[0]);
        // once only
        app.on_page_load(false, WEB);
        assert_eq!(scrolls(&log).len(), 1);
    }

    #[test]
    fn scrolling_back_only_happens_for_the_page_that_was_asked_for() {
        let (mut app, log) = app();
        app.on_page_load(true, WEB);
        app.on_page_load(false, WEB);
        let first = app.tabs.active_id();
        // nothing to scroll back to when the page was at the top, or the number is missing
        app.on_ipc(WEB, &bar("newTab", ",\"y\":0"));
        app.on_ipc("http://app.localhost/newtab", &bar("tab", &format!(",\"id\":{first}")));
        app.on_page_load(false, WEB);
        assert!(scrolls(&log).is_empty());
        // a typed address after the switch cancels it
        app.on_ipc(WEB, &bar("newTab", ",\"y\":300"));
        app.on_ipc("http://app.localhost/newtab", &bar("tab", &format!(",\"id\":{first}")));
        app.on_ipc(WEB, &bar("go", ",\"text\":\"http://example.org\""));
        app.on_page_load(false, "http://example.org");
        app.on_page_load(false, WEB);
        assert!(scrolls(&log).is_empty());
        // another address finishing is not the page that was asked for
        app.on_ipc(WEB, &bar("newTab", ",\"y\":300"));
        app.on_ipc("http://app.localhost/newtab", &bar("tab", &format!(",\"id\":{first}")));
        assert!(log.loads.borrow().last().is_some());
        app.on_page_load(false, "https://other.example/");
        assert!(scrolls(&log).is_empty());
        // a made-up number is cut down
        app.on_ipc(WEB, &bar("newTab", ",\"y\":99999999999999"));
        assert!(app.tabs.get(first).unwrap().scroll <= rules::MAX_SCROLL);
        // a web page cannot send it: without the secret nothing is read
        let before = app.tabs.get(first).unwrap().scroll;
        app.on_ipc(WEB, "{\"cmd\":\"newTab\",\"y\":5}");
        assert_eq!(app.tabs.get(first).unwrap().scroll, before);
    }

    #[test]
    fn languages_and_history_buttons() {
        let (mut app, _) = app();
        app.on_ipc(PAGE, "{\"cmd\":\"langAdd\",\"code\":\"bn\"}");
        assert!(app.state.settings.languages.iter().any(|l| l == "bn"));
        app.on_ipc(PAGE, "{\"cmd\":\"langRemove\",\"code\":\"bn\"}");
        assert!(!app.state.settings.languages.iter().any(|l| l == "bn"));
        app.state.push_history("https://example.com/", "x");
        app.on_ipc(PAGE, "{\"cmd\":\"clearHistory\"}");
        assert!(app.state.history.is_empty());
    }

    #[test]
    fn what_this_version_cannot_do_is_said_and_nothing_is_started() {
        let (mut app, log) = app();
        for c in ["backupNow", "pwAdd", "checkUpdate", "defaultMake", "sitePerm", "downloadDirChange", "proxySet"] {
            let n = evals(&log);
            app.on_ipc(PAGE, &format!("{{\"cmd\":\"{c}\"}}"));
            assert_eq!(evals(&log), n + 1, "{c}");
            assert!(last_eval(&log).contains("not in the Rust version"), "{c}");
        }
        // the page asks by itself: no message
        let n = evals(&log);
        app.on_ipc(PAGE, "{\"cmd\":\"vaultOpen\"}");
        app.on_ipc(PAGE, "{\"cmd\":\"defaultCheck\"}");
        assert_eq!(evals(&log), n);
        assert!(log.loads.borrow().is_empty());
    }

    #[test]
    fn pages_open_addresses_through_the_same_rules() {
        let (mut app, log) = app();
        app.on_ipc(PAGE, "{\"cmd\":\"openUrl\",\"text\":\"https://example.com/z\"}");
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/z");
        app.on_ipc(PAGE, "{\"cmd\":\"openUrl\",\"text\":\"about:history\"}");
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/history");
        app.on_ipc(PAGE, "{\"cmd\":\"search\",\"text\":\"file:///etc/passwd\"}");
        assert!(log.loads.borrow().last().unwrap().starts_with("https://www.google.com/search?q=file"));
        app.on_ipc(PAGE, "{\"cmd\":\"startFresh\"}");
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
    }

    #[test]
    fn single_page_sites_change_their_address() {
        let (mut app, log) = app();
        app.on_page_load(false, "https://example.com/");
        app.on_ipc(WEB, &bar("page", ",\"url\":\"https://example.com/feed/2\""));
        assert_eq!(app.tabs.active().url, "https://example.com/feed/2");
        assert!(last_eval(&log).contains("\"url\":\"https://example.com/feed/2\""));
        app.on_ipc(WEB, &bar("page", ",\"url\":\"javascript:alert(1)\""));
        assert_eq!(app.tabs.active().url, "https://example.com/feed/2");
    }

    #[test]
    fn tabs_come_back_after_a_restart() {
        let (mut app, _) = app();
        app.on_ipc(WEB, &bar("go", ",\"text\":\"example.com/one\""));
        app.on_ipc(WEB, &bar("newTab", ""));
        app.on_ipc(WEB, &bar("go", ",\"text\":\"example.com/two\""));
        app.on_ipc(WEB, &bar("newTab", ""));
        let first = app.tabs.list()[0].id;
        app.on_ipc(WEB, &bar("tab", &format!(",\"id\":{first}")));
        let saved = app.state.clone();
        let again = App::new(Log::default(), saved, TOKEN);
        assert_eq!(again.tabs.len(), 3);
        assert_eq!(again.start_url(), "https://example.com/one");
        // a saved list that has been tampered with
        let mut bad = State::default();
        bad.restore_tabs = vec!["javascript:alert(1)".into(), "file:///etc/passwd".into(), "active:7".into()];
        let again = App::new(Log::default(), bad, TOKEN);
        assert_eq!(again.tabs.len(), 1);
        assert_eq!(again.start_url(), "http://app.localhost/newtab");
    }

    #[test]
    fn texts_cannot_break_out_of_the_script() {
        let (mut app, log) = app();
        app.on_page_load(false, "https://example.com/a");
        app.on_title("</script><img src=x onerror=alert(1)>\u{2028}\"'\\");
        let e = last_eval(&log);
        assert!(!e.contains("</script>"));
        assert!(!e.contains('\u{2028}'));
        assert!(!e.contains("<img"));
    }
}
