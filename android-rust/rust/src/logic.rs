//! What the Rust phone app does with the messages of the web view: the bar that is drawn into every page, the browser's
//! own pages (settings, history, bookmarks, ...) and the page-load events.
//!
//! Nothing here knows about Android. The web view is reached through the small `Host` trait, so all of it is checked on a
//! normal computer (see the tests at the bottom of this file).

use crate::rules::{self, Tabs};
use crate::state::{Bookmark, State};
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

/// Settings that this version does not do anything with yet. They are not saved, and the pages show them switched off.
const NOT_YET: [&str; 13] = [
    "block_trackers",
    "block_ads",
    "block_popups",
    "hide_cookie_popups",
    "dark_pages",
    "use_translate",
    "offer_save_passwords",
    "autofill_passwords",
    "autofill_addresses",
    "ask_download_location",
    "show_downloads_done",
    "page_zoom",
    "cookies_3p",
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
}

/// A web address (the browser's own pages are http://app.localhost, so `loadable` alone would take them for one).
fn web(url: &str) -> bool {
    rules::loadable(url) && !rules::is_internal(url)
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
        }
        self.push_bar();
        self.persist();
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
            "newTab" => self.new_tab(),
            "tab" => {
                if id == self.tabs.active_id() {
                    self.push_bar();
                } else if self.tabs.activate(id) {
                    let u = self.tabs.active().url.clone();
                    self.begin_load(&u);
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
            s.block_trackers = false;
            s.block_ads = false;
            s.block_popups = false;
            s.hide_cookie_popups = false;
            s.dark_pages = false;
            s.use_translate = false;
            s.offer_save_passwords = false;
            s.autofill_passwords = false;
            s.autofill_addresses = false;
            s.proxy_on = false;
            s.page_zoom = 100;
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
        assert!(app.state.settings.block_ads);
        let shown = app.state_json();
        assert!(shown.ends_with("}}"));
        assert!(shown.contains("block_ads\":false") || shown.contains("block_ads: false"));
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
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"block_ads\",\"value\":false}");
        assert!(app.state.settings.block_ads);
        let n = evals(&log);
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"block_ads\",\"value\":false}");
        assert!(log.evals.borrow()[n].contains("\"type\":\"toast\""));
        assert!(log.evals.borrow()[n].contains("That is not in the Rust version"));
        // a setting that does not exist
        app.on_ipc(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"restore_tabs\",\"value\":\"x\"}");
        assert!(!app.state.restore_tabs.iter().any(|t| t == "x"));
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
