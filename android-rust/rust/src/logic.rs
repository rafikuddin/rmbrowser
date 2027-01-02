//! What the Rust phone app does with the messages of the web view: the bar that is drawn into every page, the browser's
//! own pages (settings, history, bookmarks, ...) and the page-load events.
//!
//! Nothing here knows about Android. The web view is reached through the small `Host` trait, so all of it is checked on a
//! normal computer (see the tests at the bottom of this file).

use crate::rules::{self, Tabs};
use crate::state::{self, Bookmark, State, SHORTCUTS};
use crate::translate;
use crate::videolink;
use crate::{favicon, passwords};
use serde_json::Value;

/// What the app needs from the web view.
pub trait Host {
    /// Runs a script in the page that is shown.
    fn eval(&self, js: &str);
    /// Loads an address in the web view.
    fn load(&self, url: &str);
    /// Asks something of the phone (`Bridge.java`): a line of JSON with what to do.
    fn android(&self, json: &str);
    /// Runs network work on a thread of its own; what it reports comes to `App::on_done`.
    fn spawn(&self, job: backup::Job);
}

/// The longest piece of a page the voice is given at once (Android takes 4000).
const SPEAK_MAX: usize = 3900;
/// What the toolbar inside a web page may ask for, with the secret of this run. A web page must be taken to be able to press
/// that toolbar, so nothing here shows or changes saved things beyond the page's own bookmark.
const PAGE_CMDS: [&str; 12] = [
    "barInit",
    "page",
    "openPanel",
    "home",
    "newTab",
    "voice",
    "share",
    "toggleBookmark",
    "speak",
    "speakStop",
    "listened",
    "findDone",
];

/// The messages of the bar as the panel sends them (Panel.java: a web view no web page is loaded into).
const BAR_CMDS: [&str; 35] = [
    "barInit",
    "openPanel",
    "askClaude",
    "share",
    "speak",
    "speakStop",
    "voice",
    "listened",
    "editor",
    "typed",
    "go",
    "home",
    "newTab",
    "newPrivateTab",
    "tab",
    "closeTab",
    "closeAll",
    "toggleBookmark",
    "openPage",
    "page",
    "toggleDesktop",
    "toggleSite",
    "groupNew",
    "groupAdd",
    "groupRemove",
    "groupEdit",
    "groupUngroup",
    "translatePanel",
    "translate",
    "showOriginal",
    "makeDefault",
    "siteInfo",
    "siteClear",
    "siteAbout",
    "zoomSite",
];

/// Messages of the browser's own pages that the page sends by itself (nobody pressed anything), so they get no answer.
const QUIET: [&str; 1] = ["defaultCheck"];

/// The sign-in pages of Microsoft. The add-ons never run on them (the same list as the other versions): a blocker must not
/// be able to break a sign-in or hide its consent screen.
const AUTH_HOSTS: [&str; 4] =
    ["login.microsoftonline.com", "login.live.com", "account.live.com", "login.microsoft.com"];

/// Settings that this version does not do anything with yet. They are not saved, and the pages show them switched off.
const NOT_YET: [&str; 3] = ["use_translate", "ask_download_location", "show_downloads_done"];

const NOT_YET_MSG: &str = "That is not in the Rust version of RM Browser yet.";

pub struct App<H: Host> {
    host: H,
    state: State,
    tabs: Tabs,
    token: String,
    /// The panel (address editor, tab list, menu) is over the page.
    panel_open: bool,
    loading: bool,
    /// After a load was asked for, until the web view says it started: the page that was shown before may still report
    /// that it finished, which must not be taken for the new page.
    awaiting: bool,
    /// Zoom set for sites in private tabs (never saved).
    private_zoom: std::collections::BTreeMap<String, u32>,
    /// When a video download was last asked for.
    video_asked: Option<std::time::Instant>,
    /// Each tab's logo: the site it belongs to, what its page asked for, the picture.
    icons: std::collections::HashMap<u32, (String, String, String)>,
    /// "Listen to this page" asked the phone's voice to say something.
    speaking: bool,
    /// Logos for the shortcuts of the start page (logic/home.rs).
    site_icons: home::SiteIcons,
    /// The address the web view shows (or was asked to show).
    shown: String,
    old_url: String,
    target: String,
    /// After a switch to another tab: the address that is loading and where to scroll it to when it has finished.
    restore: Option<(String, u32)>,
    /// Android already sends web links here. True until the phone says otherwise, so the menu does not flash the row.
    default_browser: bool,
    /// The question a website has put to the person, while it is open.
    ask: Option<device::Ask>,
    /// The third-party cookie switch as last sent to the web view.
    cookies_sent: Option<bool>,
    /// Saved passwords and addresses.
    auto: autofill::Auto,
    /// Counts the presses of "sign in": an answer to an old one is dropped.
    sign_in_seq: u32,
    /// The translation of the page in front (there is one web view, so one page at a time).
    tr: translate::TabTr,
    /// The web view has been told to ask for the computer version of sites.
    desktop_on: bool,
    /// Counts what is typed into the address bar, so that a late answer is not shown.
    suggest_seq: u32,
    /// Set while the sign-in page is shown in the app itself (not in the phone's web browser).
    sign_in_page: Option<backup::InPage>,
    /// A downloaded backup that waits for its backup password.
    pending_restore: Option<crate::cloud::Payload>,
    /// A message for the browser's own page, given to it when it has loaded again.
    after_load: Option<String>,
    /// Where updating the app stands.
    upd: update::Upd,
}

pub mod access;
mod autofill;
pub mod backup;
mod device;
mod home;
mod pagetr;
mod search;
mod site;
mod update;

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
        let mut tabs = Tabs::restore_lines(&state.restore_tabs);
        if state.settings.desktop_default {
            let ids: Vec<u32> = tabs.list().iter().map(|t| t.id).collect();
            for id in ids {
                tabs.set_desktop(id, true);
            }
        }
        let first = tabs.active().url.clone();
        let app = App {
            host,
            state,
            tabs,
            token: token.to_string(),
            panel_open: false,
            loading: true,
            awaiting: false,
            private_zoom: Default::default(),
            video_asked: None,
            icons: Default::default(),
            site_icons: home::load(),
            speaking: false,
            shown: first.clone(),
            old_url: String::new(),
            target: first,
            restore: None,
            default_browser: true,
            ask: None,
            cookies_sent: None,
            auto: autofill::Auto::new(),
            sign_in_page: None,
            pending_restore: None,
            suggest_seq: 0,
            after_load: None,
            sign_in_seq: 0,
            tr: translate::TabTr::default(),
            desktop_on: false,
            upd: update::Upd::new(),
        };
        // before the first page asks for anything
        app.sync_blocker();
        app
    }

    /// The address the web view starts with.
    pub fn start_url(&self) -> String {
        self.tabs.active().url.clone()
    }

    // ------------------------------------------------------------ what the web view reports

    /// A message from a page. `from` is the address of the page that sent it.
    pub fn on_ipc(&mut self, from: &str, body: &str) {
        // the translation script of a web page (see logic/pagetr.rs); what it may ask for is checked there
        if let Some(rest) = body.strip_prefix(translate::TEXT_PREFIX) {
            if web(from) {
                self.on_tr_text(rest);
            }
            return;
        }
        if let Some(rest) = body.strip_prefix(translate::STATUS_PREFIX) {
            if web(from) {
                self.on_tr_status(rest);
            }
            return;
        }
        // where the page's logo is (ui/favicon.js)
        if body.starts_with(favicon::PREFIX) {
            if web(from) {
                self.on_icon(from, body);
            }
            return;
        }
        // the Download button on a video (ui/video.js)
        if let Some(rest) = body.strip_prefix(videolink::PREFIX) {
            if web(from) && body.len() < videolink::MAX_MESSAGE {
                self.on_web_video(rest);
            }
            return;
        }
        let v: Value = match serde_json::from_str(body) {
            Ok(v) => v,
            Err(_) => return,
        };
        let cmd = str_of(&v, "cmd");
        let has_secret = v["tok"].as_str() == Some(self.token.as_str());
        if has_secret && PAGE_CMDS.contains(&cmd.as_str()) {
            self.on_bar(&cmd, &v);
        } else if rules::is_internal(from) && v["pt"].as_str() == Some(rules::page_token()) {
            // the address alone is not enough: it can already be the browser's own page while the web page that asked
            // for it is still running. Only the browser's own pages are given this secret (app.rs, serve).
            self.on_page(&cmd, &v);
        }
        // anything else is a web page talking to the browser: ignored
    }

    /// The web view started or finished loading a page.
    pub fn on_page_load(&mut self, started: bool, url: &str) {
        if started {
            self.forget_translation();
            self.awaiting = false;
            self.hide_suggestions(); // they were about the page that is going away
            self.stop_speaking(); // so was what is being read aloud, and its Pause and Stop go with the page
            // a new page starts with the top bar; Settings (with its passwords and addresses) has no use for an address
            let settings = matches!(rules::route(url).as_str(), "settings" | "passwords" | "addresses");
            self.phone(serde_json::json!({ "do": "toolbar", "hide": settings }));
        } else if self.awaiting {
            if url == self.old_url && url != self.target {
                return; // the page that was left finished late
            }
            self.awaiting = false;
        }
        let id = self.tabs.active_id();
        // Back on one of the browser's own pages in the sign-in's tab: the person left the sign-in.
        if started && rules::is_internal(url) && self.sign_in_page.as_ref().is_some_and(|s| s.tab == id) {
            self.drop_sign_in();
        }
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
            "{{\"live\":true,\"ads\":{},\"trk\":{},\"pop\":{},\"cookies\":{},\"dark\":{},\"claude\":{},\"zoom\":{},\"sites\":{},\"force\":{},\"off\":[{}]}}",
            s.block_ads,
            s.block_trackers,
            s.block_popups,
            s.hide_cookie_popups,
            s.dark_pages,
            s.claude_usage,
            s.page_zoom,
            serde_json::to_string(&self.site_zooms()).unwrap_or_else(|_| "{}".to_string()),
            s.force_zoom,
            off.join(",")
        )
    }

    /// What the script of the Download button reads (`window.__RM_VID`).
    pub fn video_cfg(&self) -> String {
        format!("{{\"ui\":{},\"phone\":true}}", rules::json_string(&self.state.settings.ui_language))
    }

    /// The Download button on a video. The phone's download manager fetches it, under a video file name. The message
    /// can come from any script of the page, so nothing in it is trusted (see videolink.rs).
    fn on_icon(&mut self, from: &str, body: &str) {
        let tab = self.tabs.active().id;
        let Some(site) = passwords::site_origin(from) else { return };
        if passwords::site_origin(&self.tabs.active().url).as_deref() != Some(site.as_str()) {
            return;
        }
        let old = self.icons.get(&tab).filter(|i| i.0 == site);
        if old.is_some_and(|i| i.1 == body) {
            return;
        }
        let list = favicon::parse(body);
        if list.is_empty() {
            return;
        }
        // the same site keeps its logo while the new one is on its way
        let now = old.map(|i| i.2.clone()).unwrap_or_default();
        self.icons.insert(tab, (site, body.to_string(), now));
        let asked = body.to_string();
        self.host.spawn(Box::new(move |done| {
            let icon = favicon::fetch(&list).unwrap_or_default();
            done(backup::Done::Icon { tab, asked, icon });
        }));
    }

    fn on_web_video(&mut self, json: &str) {
        // one a second is enough: a page could ask over and over
        if self.video_asked.is_some_and(|t| t.elapsed().as_millis() < 1000) {
            return;
        }
        let Some(w) = videolink::parse(json) else { return };
        self.video_asked = Some(std::time::Instant::now());
        if !w.playlists.is_empty() {
            // Java adds the folder and the cookies, then video_stream takes over
            let ask = serde_json::json!({ "do": "videoStream", "ask": json, "url": w.url.as_str() });
            self.host.android(&ask.to_string());
            return;
        }
        let name = videolink::file_name(&w.url, None);
        let ask = serde_json::json!({
            "do": "videoDownload",
            "url": w.url.as_str(),
            "name": name,
            "mime": videolink::mime_of(&name),
            "ua": w.ua,
            "referer": w.referer.unwrap_or_default(),
        });
        self.host.android(&ask.to_string());
        self.host.eval("window.__rmVideoSay&&window.__rmVideoSay('started')");
    }

    /// Tells the blocker in the web view itself how the switches are set (see adblock.rs).
    fn sync_blocker(&self) {
        let s = &self.state.settings;
        crate::adblock::set(crate::adblock::Switches {
            ads: s.block_ads,
            trackers: s.block_trackers,
            popups: s.block_popups,
            off: s.addon_off_sites.iter().map(String::as_str).chain(AUTH_HOSTS).map(str::to_lowercase).collect(),
        });
    }

    /// Sends the switches to the web page that is shown (the pages of the browser itself have no add-ons).
    fn push_addons(&self) {
        self.sync_blocker();
        // the language of the Download button on videos, as it is now
        self.host.eval(&format!("window.__rmVideo&&(window.__RM_VID={})", self.video_cfg()));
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
        self.count_use(cmd);
        match cmd {
            "voice" => self.phone(serde_json::json!({ "do": "voice" })),
            "barInit" => {
                let title = str_of(v, "title");
                if !title.is_empty() && str_of(v, "url") == self.tabs.active().url {
                    self.on_title(&title);
                } else {
                    self.push_bar();
                }
            }
            "openPanel" => {
                let panel = str_of(v, "panel");
                if ["editor", "tabs", "menu", "translate", "site"].contains(&panel.as_str()) {
                    self.remember_scroll(v);
                    let flag = |k: &str| v[k].as_bool().unwrap_or(false);
                    let info = serde_json::json!({
                        "type": "open", "panel": panel, "back": flag("back"), "forward": flag("forward"),
                        "reading": flag("reading"), "listening": flag("listening"),
                    });
                    self.open_panel(&info.to_string());
                }
            }
            "editor" => self.push_editor(),
            "typed" => self.typed(&str_of(v, "text")),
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
            "home" => self.go_home(),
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
            "newPrivateTab" => {
                self.remember_scroll(v);
                self.new_private_tab();
            }
            "toggleBookmark" => self.toggle_bookmark(),
            "toggleDesktop" => self.toggle_desktop(),
            "toggleSite" => self.toggle_site(),
            "siteInfo" => self.site_info(),
            "siteClear" => self.site_clear(),
            "siteAbout" => self.site_about(),
            "zoomSite" => self.zoom_site(v["step"].as_i64().unwrap_or(0) > 0),
            "groupNew" => {
                let id = self.tabs.active_id();
                let color = v["color"].as_u64().and_then(|c| u8::try_from(c).ok()).unwrap_or(0);
                if self.tabs.new_group(id, &str_of(v, "name"), color).is_some() {
                    self.groups_changed();
                } else {
                    self.toast(if self.tabs.active().private {
                        "Private tabs cannot be put in a group."
                    } else {
                        "There are too many tab groups."
                    });
                }
            }
            "groupAdd" => {
                let id = self.tabs.active_id();
                let g = v["group"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
                if self.tabs.add_to_group(id, g) {
                    self.groups_changed();
                }
            }
            "groupRemove" => {
                let id = self.tabs.active_id();
                if self.tabs.remove_from_group(id) {
                    self.groups_changed();
                }
            }
            "groupEdit" => {
                let g = v["group"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
                let name = v["name"].as_str();
                let color = v["color"].as_u64().and_then(|c| u8::try_from(c).ok());
                if self.tabs.edit_group(g, name, color) {
                    self.groups_changed();
                }
            }
            "groupUngroup" => {
                let g = v["group"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
                if self.tabs.ungroup(g) {
                    self.groups_changed();
                }
            }
            "share" => {
                // the address the browser knows for the tab, not one that is handed in
                let t = self.tabs.active();
                if web(&t.url) {
                    self.phone(serde_json::json!({ "do": "share", "url": t.url, "title": t.title }));
                }
            }
            "speak" => {
                // a piece of the page for the phone's voice (the web view has none); the answer is "spoken"
                let text: String = str_of(v, "text").chars().take(SPEAK_MAX).collect();
                let lang: String =
                    str_of(v, "lang").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(35).collect();
                if !text.trim().is_empty() {
                    self.speaking = true;
                    self.phone(serde_json::json!({ "do": "speak", "id": id, "text": text, "lang": lang }));
                }
            }
            "speakStop" => self.stop_speaking(),
            "translatePanel" => self.push_langs(),
            "askClaude" => self.ask_claude(&str_of(v, "kind")),
            "translate" => self.translate_page(&str_of(v, "code")),
            "showOriginal" => self.show_original(),
            "makeDefault" => self.phone(serde_json::json!({ "do": "defaultMake" })),
            "openPage" => {
                let page = str_of(v, "page");
                self.navigate(&rules::internal(&page));
            }
            "findDone" => self.phone(serde_json::json!({ "do": "toolbar", "hide": false })),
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

    /// For "Based on your usage": how often each action of the toolbar shortcut is used. Private tabs are not counted.
    fn count_use(&mut self, cmd: &str) {
        let what = match cmd {
            "newTab" => "newtab",
            "share" => "share",
            "voice" => "voice",
            "translate" => "translate",
            "toggleBookmark" => "bookmark",
            "listened" => "listen",
            _ => return,
        };
        if self.tabs.active().private {
            return;
        }
        let before = self.shortcut();
        let n = self.state.settings.toolbar_uses.entry(what.to_string()).or_insert(0);
        *n = n.saturating_add(1);
        self.state.save();
        if self.shortcut() != before {
            self.push_bar();
        }
    }

    /// The action used most; a new tab when there is nothing to go by, or on a tie with it.
    fn shortcut_pick(&self) -> &'static str {
        let uses = |k: &str| self.state.settings.toolbar_uses.get(k).copied().unwrap_or(0);
        SHORTCUTS.iter().fold(SHORTCUTS[0], |best, k| if uses(k) > uses(best) { k } else { best })
    }

    /// The action of the toolbar shortcut as it is now, or "" when the shortcut is off.
    fn shortcut(&self) -> String {
        let s = &self.state.settings;
        match s.toolbar_shortcut.as_str() {
            _ if !s.toolbar_shortcut_on => String::new(),
            "auto" => self.shortcut_pick().to_string(),
            chosen => chosen.to_string(),
        }
    }

    fn stop_speaking(&mut self) {
        if std::mem::take(&mut self.speaking) {
            self.phone(serde_json::json!({ "do": "speakStop" }));
        }
    }

    /// The bar says how far down the page is when the person goes to another tab: kept for when they come back.
    fn remember_scroll(&mut self, v: &Value) {
        // only the toolbar in the page knows where it is scrolled to (the panel sends no "y")
        let Some(y) = v["y"].as_u64() else { return };
        if web(&self.shown) {
            let y = y.min(u64::from(rules::MAX_SCROLL));
            let id = self.tabs.active_id();
            self.tabs.set_scroll(id, y as u32);
        }
    }

    /// Home: the address chosen under Settings, Appearance, or else the start page of this kind of tab.
    fn go_home(&mut self) {
        let st = &self.state.settings;
        let chosen = rules::resolve(&st.home_url, &st.engine, st.https_only);
        let start = rules::internal(if self.tabs.active().private { "private" } else { "newtab" });
        let url = chosen.filter(|u| rules::route(u) != "newtab").unwrap_or(start);
        self.navigate(&url);
    }

    fn new_tab(&mut self) {
        match self.tabs.open(&rules::internal("newtab")) {
            Some(id) => {
                if self.state.settings.desktop_default {
                    self.tabs.set_desktop(id, true);
                }
                let u = self.tabs.active().url.clone();
                self.begin_load(&u);
            }
            None => self.toast("There are too many tabs open. Close one first."),
        }
    }

    fn new_private_tab(&mut self) {
        match self.tabs.open_private(&rules::internal("private")) {
            Some(id) => {
                if self.state.settings.desktop_default {
                    self.tabs.set_desktop(id, true);
                }
                let u = self.tabs.active().url.clone();
                self.begin_load(&u);
            }
            None => self.toast("There are too many tabs open. Close one first."),
        }
    }

    /// The tab groups changed: the tab list is drawn again and the new arrangement is kept.
    fn groups_changed(&mut self) {
        self.push_bar();
        self.persist();
    }

    /// "Desktop site" for the tab in front: the phone's web view is told to ask as a computer does (`Bridge.java`), the
    /// page is loaded again, and the bar script lays it out 1024 pixels wide.
    fn toggle_desktop(&mut self) {
        let tab = self.tabs.active().clone();
        if !web(&tab.url) {
            self.toast("Desktop site is for web pages.");
            return;
        }
        self.tabs.set_desktop(tab.id, !tab.desktop);
        self.toast(if tab.desktop { "Desktop site is off for this tab" } else { "Desktop site is on for this tab" });
        self.begin_load(&tab.url);
        // an address with "#" only jumps on the page when it is loaded again, so the page is also told to reload
        if tab.url.contains('#') {
            self.host.eval("location.reload()");
        }
    }

    /// The site of the page in front as the add-ons know it (no "www.", no port), or None for a page that is not a web
    /// page and for the sign-in pages, where the add-ons never run.
    fn addon_site(&self) -> Option<String> {
        let url = &self.tabs.active().url;
        if !web(url) {
            return None;
        }
        let host = rules::host_of(url);
        let host = host.split(':').next().unwrap_or("");
        let site = state::clean_site(host)?;
        if AUTH_HOSTS.contains(&site.as_str()) {
            None
        } else {
            Some(site)
        }
    }

    /// Pause (or turn back on) the add-ons on the site of the page in front. The page is loaded again.
    fn toggle_site(&mut self) {
        let site = match self.addon_site() {
            Some(s) => s,
            None => {
                self.toast("Add-ons do not run on this page.");
                return;
            }
        };
        let url = self.tabs.active().url.clone();
        let list = &mut self.state.settings.addon_off_sites;
        let paused = list.iter().any(|x| *x == site);
        if paused {
            list.retain(|x| *x != site);
        } else if list.len() >= 200 {
            self.toast("Too many sites are on the list of paused sites.");
            return;
        } else {
            list.push(site.clone());
        }
        self.state.save();
        self.push_state();
        self.toast(&if paused {
            format!("Add-ons are back on for {site}")
        } else {
            format!("Add-ons are paused on {site}")
        });
        self.begin_load(&url);
    }

    /// The list of languages for the Translate panel: the preferred ones first, then all of them.
    fn push_langs(&self) {
        let st = &self.state.settings;
        let target = translate::target(&st.translate_target, &st.languages);
        let mut mine: Vec<String> = vec![];
        for l in &st.languages {
            let b = translate::base(l);
            if !b.is_empty() && !mine.contains(&b) && translate::google_code(&b).is_some() {
                mine.push(b);
            }
        }
        let item =
            |c: &str| format!("{{\"c\":{},\"n\":{}}}", rules::json_string(c), rules::json_string(&translate::name(c)));
        let mine_json: Vec<String> = mine.iter().map(|c| item(c)).collect();
        let all_json: Vec<String> = translate::targets().iter().map(|(c, _)| item(c)).collect();
        let msg = format!(
            "{{\"type\":\"langs\",\"target\":{},\"mine\":[{}],\"all\":[{}]}}",
            rules::json_string(&target),
            mine_json.join(","),
            all_json.join(",")
        );
        self.send_panel(&msg);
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
        // another address was asked for in the sign-in's tab: the person left it
        if self.sign_in_page.as_ref().is_some_and(|s| s.tab == id) {
            self.drop_sign_in();
        }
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
        self.ask = None; // the page that asked is going away
        self.hide_suggestions();
        self.sync_cookies();
        self.forget_translation();
        self.show_desktop();
        self.host.load(url);
        self.push_bar();
        self.persist();
    }

    fn record_history(&mut self, url: &str) {
        if !web(url) {
            return;
        }
        // the steps of a sign-in are not places to go back to (and their addresses carry one-time codes)
        if self.sign_in_page.as_ref().is_some_and(|s| s.tab == self.tabs.active_id()) {
            return;
        }
        let tab = self.tabs.active();
        if tab.private {
            return; // what is read in a private tab is not written down
        }
        let title = if tab.title.is_empty() { rules::host_of(url) } else { tab.title.clone() };
        self.state.push_history(url, &title);
        self.state.save();
    }

    fn fix_history_title(&mut self, title: &str) {
        if self.tabs.active().private {
            return;
        }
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

    /// Remembers the open tabs for the next start: the addresses of the tabs that are not private, the tab groups, and last
    /// which tab was active (see `Tabs::save_lines`).
    fn persist(&mut self) {
        self.sync_blocker();
        let urls = self.tabs.save_lines();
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

    /// Sends the panel its page: the toolbar's script, in the mode that no web page is ever given.
    pub fn load_panel(&self, html: &str) {
        self.phone(serde_json::json!({ "do": "panelPage", "html": html }));
    }

    /// A message for the panel. Nothing is sent while it is closed.
    fn send_panel(&self, msg: &str) {
        // open or not: when it is closed it is the top bar above the page, which has to be told how things stand
        self.phone(serde_json::json!({ "do": "panelJs", "js": format!("window.__rmBar&&window.__rmBar({msg})") }));
    }

    /// Puts the panel over the page: first how things stand, then what to show.
    fn open_panel(&mut self, what: &str) {
        self.panel_open = true;
        self.push_bar();
        self.send_panel(what);
        self.phone(serde_json::json!({ "do": "panel", "show": true }));
    }

    fn close_panel(&mut self) {
        self.panel_open = false;
        self.phone(serde_json::json!({ "do": "panel", "show": false }));
    }

    /// A message of the panel.
    pub(super) fn on_panel(&mut self, body: &str) {
        let Ok(v) = serde_json::from_str::<Value>(body) else { return };
        let cmd = str_of(&v, "cmd");
        match cmd.as_str() {
            "panelClosed" => self.close_panel(),
            "panelToast" => {
                let text: String = str_of(&v, "msg").chars().take(160).collect();
                self.toast(&text);
            }
            "pageDo" => {
                let what = str_of(&v, "what");
                if ["back", "forward", "reload", "find", "listen", "listenStop", "reading"].contains(&what.as_str()) {
                    self.close_panel();
                    self.send_bar(&serde_json::json!({ "type": "do", "what": what }).to_string());
                    if what == "find" {
                        // the box of Find in page is the page's own, and takes the place of the top bar
                        self.phone(serde_json::json!({ "do": "toolbar", "hide": true }));
                        self.phone(serde_json::json!({ "do": "keyboard" }));
                    }
                }
            }
            c if BAR_CMDS.contains(&c) => self.on_bar(c, &v),
            _ => {}
        }
    }

    fn push_bar(&self) {
        let t = self.tabs.active();
        let bookmarked = self.state.bookmarks.iter().any(|b| b.url == t.url);
        let site = self.addon_site();
        let paused = site.as_ref().map(|s| self.state.settings.addon_off_sites.iter().any(|x| x == s)).unwrap_or(false);
        let site_json = site.as_deref().map(rules::json_string).unwrap_or_else(|| "null".to_string());
        let msg = format!(
            "{{\"type\":\"bar\",\"url\":{},\"display\":{},\"title\":{},\"loading\":{},\"bookmarked\":{},\"theme\":{},\
             \"web\":{},\"canDefault\":{},\"site\":{},\"paused\":{},\"private\":{},\"desktop\":{},\"translated\":{},\"home\":{},\"shortcut\":{},\"uiLang\":{},\"count\":{},\"zoom\":{},\"offerSimple\":{}",
            rules::json_string(&t.url),
            rules::json_string(&rules::display(&t.url)),
            rules::json_string(&t.title),
            self.loading,
            bookmarked,
            rules::json_string(&self.state.settings.theme),
            web(&t.url),
            !self.default_browser,
            site_json,
            paused,
            t.private,
            t.desktop && web(&t.url),
            self.translated(),
            self.state.settings.show_home,
            rules::json_string(&self.shortcut()),
            rules::json_string(&self.state.settings.ui_language),
            self.tabs.count(t.private),
            // the zoom row of the menu, when it is wanted
            self.page_zoom_here().filter(|_| self.state.settings.zoom_menu).map_or("null".to_string(), |z| z.to_string()),
            self.state.settings.simplified_view && web(&t.url)
        );
        // the page is told how many tabs there are; which ones is for the panel only
        self.send_bar(&format!("{msg}}}"));
        if !self.panel_open {
            // the top bar only needs to know how many there are
            self.send_panel(&format!("{msg}}}"));
            return;
        }
        let tabs = self.tabs.json_with(|t| {
            let (site, _, icon) = self.icons.get(&t.id)?;
            (!icon.is_empty() && passwords::site_origin(&t.url).as_deref() == Some(site)).then_some(icon.as_str())
        });
        self.send_panel(&format!("{msg},\"tabs\":{tabs}}}"));
    }

    /// The list under the address box: recent searches, and the sites the typed words are matched against.
    fn push_editor(&self) {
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
            "{{\"type\":\"editor\",\"recents\":[{}],\"pages\":[{}]}}",
            recents_json.join(","),
            pages_json.join(",")
        );
        self.send_panel(&msg);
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
        }
        let base = serde_json::to_string(&st).unwrap_or_else(|_| "{}".to_string());
        let head = base.trim_end().strip_suffix('}').unwrap_or("{").to_string();
        let sep = if head.trim_end().ends_with('{') { "" } else { "," };
        let mut out = head;
        out.push_str(sep);
        out.push_str("\"rustPhone\":true,");
        let default = if self.default_browser { "yes" } else { "no" };
        out.push_str(&format!("\"default_browser\":{{\"status\":\"{default}\"}},"));
        out.push_str(&format!("\"siteIcons\":{},", self.shown_site_icons()));
        out.push_str(&format!("\"shortcutPick\":\"{}\",", self.shortcut_pick()));
        out.push_str("\"pw\":");
        out.push_str(&self.auto.state().to_string());
        out.push('}');
        out
    }

    fn push_state(&self) {
        let msg = format!(
            "{{\"type\":\"state\",\"state\":{},\"os\":\"android\",\"update\":{}}}",
            self.state_json(),
            self.update_json()
        );
        // never into a web page: this holds the history, the bookmarks and the names of the saved logins
        self.to_page(&msg);
    }

    // ------------------------------------------------------------ the browser's own pages

    fn on_page(&mut self, cmd: &str, v: &Value) {
        match cmd {
            "" => {}
            "getState" => {
                self.push_state();
                if let Some(msg) = self.after_load.take() {
                    self.to_page(&msg);
                }
            }
            "focusBar" => self.open_panel(r#"{"type":"open","panel":"editor"}"#),
            // the buttons of the start page
            "voice" => self.phone(serde_json::json!({ "do": "voice" })),
            "newPrivateTab" => self.on_bar(cmd, v),
            "search" | "openUrl" => {
                let text = str_of(v, "text");
                let engine = self.state.settings.engine.clone();
                if let Some(u) = rules::resolve(&text, &engine, self.state.settings.https_only) {
                    self.navigate(&u);
                }
            }
            "startFresh" => self.navigate(&rules::internal("newtab")),
            "setSetting" => self.set_setting(v),
            "zoomReset" => self.zoom_forget(&str_of(v, "site")),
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
                self.forget_site_icons();
                self.push_state();
                self.toast("Browsing history cleared");
            }
            "sitePerm" | "siteReset" | "siteResetAll" => self.site_command(cmd, v),
            "vaultOpen" | "vaultRetry" | "vaultReset" | "pwAdd" | "pwEdit" | "pwDelete" | "pwNeverRemove"
            | "pwReveal" | "addrSave" | "addrDelete" => self.vault_command(cmd, v),
            "setItem" | "setFrequency" | "setWifi" | "connect" | "signInCancel" | "disconnect" | "backupNow"
            | "listBackups" | "restore" | "deleteBackup" | "bkPassword" | "restoreSecrets" | "restoreCancel"
            | "restorePending" => self.backup_command(cmd, v),
            "checkUpdate" | "downloadUpdate" | "installUpdate" | "setUpdateAuto" => self.update_command(cmd, v),
            "downloadOpen" => self.download_open(v),
            "openDownloads" | "notifSettings" | "appSettings" | "defaultMake" | "defaultSettings" => {
                self.phone(serde_json::json!({ "do": cmd }))
            }
            "downloadsClear" => {
                self.state.downloads.clear();
                self.state.save();
                self.push_state();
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
                "zoom_menu" => st.zoom_menu = flag,
                "force_zoom" => st.force_zoom = flag,
                "simplified_view" => st.simplified_view = flag,
                "claude_usage" => st.claude_usage = flag,
                "page_zoom" => st.page_zoom = text.trim().parse::<u32>().unwrap_or(100).clamp(25, 300),
                "show_home" => st.show_home = flag,
                "ui_language" if state::UI_LANGUAGES.contains(&text.as_str()) => st.ui_language = text,
                "toolbar_shortcut_on" => st.toolbar_shortcut_on = flag,
                "toolbar_shortcut" if text == "auto" || SHORTCUTS.contains(&text.as_str()) => {
                    st.toolbar_shortcut = text
                }
                "suggest_search" => st.suggest_search = flag,
                "home_url" => st.home_url = text.trim().to_string(),
                "show_sync_button" => st.show_sync_button = flag,
                "show_tab_search" => st.show_tab_search = flag,
                "vertical_tabs" => st.vertical_tabs = flag,
                "ctrl_tab_recent" => st.ctrl_tab_recent = flag,
                "hover_cards" => st.hover_cards = flag,
                "spell_check" => st.spell_check = flag,
                "perm_location" if ["ask", "block"].contains(&text.as_str()) => st.perm_location = text,
                "perm_camera" if ["ask", "block"].contains(&text.as_str()) => st.perm_camera = text,
                "perm_microphone" if ["ask", "block"].contains(&text.as_str()) => st.perm_microphone = text,
                "cookies_3p" if ["allow", "incognito", "block"].contains(&text.as_str()) => st.cookies_3p = text,
                "desktop_default" => st.desktop_default = flag,
                "offer_save_passwords" => st.offer_save_passwords = flag,
                "autofill_passwords" => st.autofill_passwords = flag,
                "autofill_addresses" => st.autofill_addresses = flag,
                _ => {}
            }
        }
        self.state.save();
        self.sync_cookies();
        self.push_state();
        self.push_bar();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone, Default)]
    pub struct Log {
        pub evals: Rc<RefCell<Vec<String>>>,
        pub loads: Rc<RefCell<Vec<String>>>,
        pub asks: Rc<RefCell<Vec<String>>>,
        /// Network work that was asked for. It is never run here.
        pub jobs: Rc<RefCell<Vec<backup::Job>>>,
    }

    impl Host for Log {
        fn eval(&self, js: &str) {
            self.evals.borrow_mut().push(js.to_string());
        }
        fn load(&self, url: &str) {
            self.loads.borrow_mut().push(url.to_string());
        }
        fn android(&self, json: &str) {
            self.asks.borrow_mut().push(json.to_string());
        }
        fn spawn(&self, job: backup::Job) {
            self.jobs.borrow_mut().push(job);
        }
    }

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";
    const PAGE: &str = "http://app.localhost/settings";
    pub const WEB: &str = "https://example.com/a";

    pub fn app() -> (App<Log>, Log) {
        // every test uses its own data folder, so nothing is read from or written to the real one
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let dir =
            std::env::temp_dir().join(format!("rmphone-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        // held until the app has noted where its files are: the tests run side by side
        static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("XDG_DATA_HOME", &dir);
        let log = Log::default();
        let app = App::new(log.clone(), State::default(), TOKEN);
        (app, log)
    }

    pub fn bar(cmd: &str, extra: &str) -> String {
        format!("{{\"cmd\":\"{cmd}\",\"tok\":\"{TOKEN}\"{extra}}}")
    }

    /// A message as the app gets it: the toolbar in a page may only say a few things and the rest comes from the panel;
    /// the browser's own pages put their secret into what they send.
    impl App<Log> {
        pub(crate) fn say(&mut self, from: &str, body: &str) {
            let Ok(mut v) = serde_json::from_str::<Value>(body) else { return self.on_ipc(from, body) };
            if v["tok"] == TOKEN && !PAGE_CMDS.contains(&v["cmd"].as_str().unwrap_or("")) {
                self.panel_open = true;
                self.on_panel(body);
            } else if v.get("tok").is_none() && v.is_object() && rules::is_internal(from) {
                v["pt"] = rules::page_token().into();
                self.on_ipc(from, &v.to_string());
            } else {
                self.on_ipc(from, body);
            }
        }
    }

    /// The last thing the panel was sent.
    pub fn last_panel(log: &Log) -> String {
        let asks = log.asks.borrow();
        let mut all = asks.iter().rev().filter_map(|a| serde_json::from_str::<Value>(a).ok());
        all.find(|v| v["do"] == "panelJs").and_then(|v| v["js"].as_str().map(str::to_string)).unwrap_or_default()
    }

    fn last_eval(log: &Log) -> String {
        log.evals.borrow().last().cloned().unwrap_or_default()
    }

    /// The toolbar shortcut as the bar is told now.
    fn bar_after(app: &mut App<Log>, log: &Log) -> String {
        app.say(WEB, &bar("barInit", ""));
        bar_field(log, "shortcut")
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
    fn sharing_and_reading_aloud() {
        let (mut app, log) = app();
        let asked = |log: &Log| -> Vec<serde_json::Value> {
            log.asks
                .borrow()
                .iter()
                .map(|a| serde_json::from_str(a).unwrap())
                .filter(|v: &serde_json::Value| matches!(v["do"].as_str(), Some("share" | "speak" | "speakStop")))
                .collect()
        };
        // nothing to share on a browser page, and a web page without the secret can ask for none of it
        app.say(WEB, &bar("share", ""));
        app.say(WEB, "{\"cmd\":\"share\"}");
        app.say(WEB, "{\"cmd\":\"speak\",\"id\":1,\"text\":\"hi\"}");
        assert!(asked(&log).is_empty());
        show(&mut app, "https://www.example.com/news/a?id=7");
        app.say(WEB, &bar("share", ",\"url\":\"https://evil.example/\""));
        assert_eq!(asked(&log)[0]["do"], "share");
        assert_eq!(asked(&log)[0]["url"], "https://www.example.com/news/a?id=7");
        // a piece is handed to the phone's voice, and how it went comes back to the bar
        app.say(WEB, &bar("speak", ",\"id\":9,\"text\":\"Hello there\",\"lang\":\"en-US\\\"}\""));
        let said = asked(&log).pop().unwrap();
        assert_eq!(
            (said["id"].as_u64(), said["text"].as_str(), said["lang"].as_str()),
            (Some(9), Some("Hello there"), Some("en-US"))
        );
        app.on_android("{\"ev\":\"spoken\",\"id\":9,\"result\":\"done\"}");
        assert!(last_eval(&log).contains("\"type\":\"spoken\",\"id\":9,\"result\":\"done\""));
        app.on_android("{\"ev\":\"spoken\",\"id\":9,\"result\":\"x\\\"}\"}");
        assert!(last_eval(&log).contains("\"result\":\"failed\""));
        // going to another page stops the voice, once
        app.on_page_load(true, "https://example.org/");
        assert_eq!(asked(&log).pop().unwrap()["do"], "speakStop");
        let n = asked(&log).len();
        app.on_page_load(true, "https://example.org/b");
        assert_eq!(asked(&log).len(), n);
    }

    #[test]
    fn the_toolbar_shortcut() {
        let (mut app, log) = app();
        assert_eq!(bar_after(&mut app, &log), "\"newtab\"");
        // "Based on your usage": the action used most, not counting private tabs
        show(&mut app, "https://www.example.com/news");
        app.say(WEB, &bar("share", ""));
        assert_eq!(bar_after(&mut app, &log), "\"share\"");
        app.say(WEB, &bar("newPrivateTab", ""));
        for _ in 0..3 {
            app.say(WEB, &bar("listened", ""));
        }
        assert_eq!(bar_after(&mut app, &log), "\"share\"");
        // a chosen action, then off; nonsense changes nothing
        let set = |app: &mut App<Log>, k: &str, v: &str| {
            app.say(PAGE, &format!("{{\"cmd\":\"setSetting\",\"key\":\"{k}\",\"value\":{v}}}"));
        };
        set(&mut app, "toolbar_shortcut", "\"voice\"");
        set(&mut app, "toolbar_shortcut", "\"rm -rf\"");
        assert_eq!(bar_after(&mut app, &log), "\"voice\"");
        set(&mut app, "toolbar_shortcut_on", "false");
        assert_eq!(bar_after(&mut app, &log), "\"\"");
        // voice search: asks the phone, then searches for what was heard
        app.say(WEB, "{\"cmd\":\"voice\"}");
        assert!(!log.asks.borrow().iter().any(|a| a.contains("\"voice\"")));
        app.say(WEB, &bar("voice", ""));
        assert!(log.asks.borrow().iter().any(|a| a.contains("\"do\":\"voice\"")));
        app.on_android("{\"ev\":\"heard\",\"text\":\"tide tables\"}");
        assert!(log.loads.borrow().last().unwrap().contains("tide"));
    }

    #[test]
    fn a_video_on_a_web_page_can_be_downloaded() {
        let (mut app, log) = app();
        let ask = r#"rmvid:{"u":"https://cdn.test/a%20b.webm?k=1","ua":"UA","r":"https://site.test/watch"}"#;
        app.say("https://site.test/watch", r#"rmvid:{"u":"file:///sdcard/x"}"#);
        app.say("https://site.test/watch", ask);
        app.say("https://site.test/watch", ask); // straight again: ignored
        let asks: Vec<String> = log.asks.borrow().iter().filter(|a| a.contains("videoDownload")).cloned().collect();
        assert_eq!(asks.len(), 1, "{asks:?}");
        let v: Value = serde_json::from_str(&asks[0]).unwrap();
        assert_eq!(v["name"], "a b.webm");
        assert_eq!(v["mime"], "video/webm");
        assert_eq!(v["referer"], "https://site.test/");
    }

    #[test]
    fn a_streamed_video_is_fetched_on_its_own_thread() {
        let (mut app, log) = app();
        let ask = r#"rmvid:{"h":["https://cdn.test/m.m3u8"],"t":"Clip","r":"https://site.test/w"}"#;
        app.say("https://site.test/w", ask);
        let asked = log.asks.borrow().iter().find(|a| a.contains("videoStream")).cloned().unwrap();
        let v: Value = serde_json::from_str(&asked).unwrap();
        assert_eq!(v["url"], "https://cdn.test/m.m3u8");
        let back = serde_json::json!({ "ev": "videoStream", "ask": v["ask"], "dir": "/tmp", "cookie": "" });
        app.on_android(&back.to_string());
        assert_eq!(log.jobs.borrow().len(), 1);
        app.on_done(backup::Done::VideoSaved { path: "/x/Clip.ts".into(), name: "Clip.ts".into(), ok: true });
        assert!(log.asks.borrow().iter().any(|a| a.contains("videoStore") && a.contains("video/mp2t")));
    }

    #[test]
    fn web_pages_cannot_talk_to_the_browser() {
        let (mut app, log) = app();
        // no secret
        app.say(WEB, "{\"cmd\":\"newTab\"}");
        app.say(WEB, "{\"cmd\":\"clearHistory\"}");
        app.say(WEB, "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}");
        // a wrong secret
        app.say(WEB, "{\"cmd\":\"newTab\",\"tok\":\"nope\"}");
        // another site whose address only begins like the browser's own
        app.say(
            "http://app.localhost.evil.com/settings",
            "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}",
        );
        app.say("http://app.localhostx/settings", "{\"cmd\":\"getState\"}");
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.state.settings.theme, "System");
        assert_eq!(evals(&log), 0);
        assert!(log.loads.borrow().is_empty());
        // the secret does not make a page command out of a web page
        app.say(WEB, &bar("clearHistory", ""));
        app.say(WEB, &bar("setSetting", ",\"key\":\"theme\",\"value\":\"Dark\""));
        assert_eq!(app.state.settings.theme, "System");
        assert_eq!(evals(&log), 0);
        // junk
        app.say(PAGE, "not json");
        app.say(PAGE, "");
        app.say(PAGE, "[1,2]");
        assert_eq!(evals(&log), 0);
    }

    #[test]
    fn the_bar_works_on_any_page_with_the_secret() {
        let (mut app, log) = app();
        app.say(WEB, &bar("newTab", ""));
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
        assert!(last_eval(&log).contains("\"type\":\"bar\""));
        // answers go to a function that has the first 16 letters of the secret in its name
        assert!(last_eval(&log).starts_with("window[\"__rm0123456789abcdef\"]&&window[\"__rm0123456789abcdef\"]({"));
    }

    #[test]
    fn typing_in_the_address_box() {
        let (mut app, log) = app();
        app.say(WEB, &bar("go", ",\"text\":\"example.com/x\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/x");
        app.say(WEB, &bar("go", ",\"text\":\"http://example.org\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.org"); // https only
        app.say(WEB, &bar("go", ",\"text\":\"room heater\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.google.com/search?q=room+heater");
        app.say(WEB, &bar("go", ",\"text\":\"example.com\",\"search\":true"));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.google.com/search?q=example.com");
        // things that are not web addresses are searched for, never loaded
        let n = log.loads.borrow().len();
        app.say(WEB, &bar("go", ",\"text\":\"javascript:alert(1)\""));
        assert!(log.loads.borrow().last().unwrap().starts_with("https://www.google.com/search?q=javascript"));
        assert_eq!(log.loads.borrow().len(), n + 1);
        app.say(WEB, &bar("go", ",\"text\":\"   \""));
        assert_eq!(log.loads.borrow().len(), n + 1);
        app.say(WEB, &bar("go", ",\"text\":\"about:settings\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/settings");
    }

    #[test]
    fn home_goes_to_the_chosen_page_or_the_start_page() {
        let (mut app, log) = app();
        let press = |app: &mut App<Log>| {
            app.say(WEB, &bar("home", ""));
            log.loads.borrow().last().unwrap().clone()
        };
        app.navigate(WEB);
        assert_eq!(press(&mut app), rules::internal("newtab"));
        app.state.settings.home_url = "example.org".into();
        assert_eq!(press(&mut app), "https://example.org");
        app.state.settings.home_url = "about:newtab".into();
        app.say(WEB, &bar("newPrivateTab", ""));
        app.navigate(WEB);
        assert_eq!(press(&mut app), rules::internal("private"));
        // the bar is told whether to draw the button, and a web page cannot press it without the secret
        assert!(log.evals.borrow().iter().any(|e| e.contains("\\\"home\\\":true") || e.contains("\"home\":true")));
        app.navigate(WEB);
        let loads = log.loads.borrow().len();
        app.say(WEB, r#"{"cmd":"home"}"#);
        assert_eq!(log.loads.borrow().len(), loads);
    }

    #[test]
    fn tabs_open_switch_and_close() {
        let (mut app, log) = app();
        app.say(WEB, &bar("go", ",\"text\":\"example.com\""));
        app.on_page_load(true, "https://example.com/");
        app.on_page_load(false, "https://example.com/");
        app.say(WEB, &bar("newTab", ""));
        assert_eq!(app.tabs.len(), 2);
        let first = app.tabs.list()[0].id;
        let second = app.tabs.list()[1].id;
        assert_eq!(app.tabs.active_id(), second);
        // back to the first tab: its address is loaded again
        app.say(WEB, &bar("tab", &format!(",\"id\":{first}")));
        assert_eq!(app.tabs.active_id(), first);
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/");
        // the tab that is shown again is not loaded again
        let n = log.loads.borrow().len();
        app.say(WEB, &bar("tab", &format!(",\"id\":{first}")));
        assert_eq!(log.loads.borrow().len(), n);
        // a tab that is not there
        app.say(WEB, &bar("tab", ",\"id\":999"));
        app.say(WEB, &bar("closeTab", ",\"id\":999"));
        assert_eq!(app.tabs.len(), 2);
        // closing a tab that is not shown loads nothing
        app.say(WEB, &bar("closeTab", &format!(",\"id\":{second}")));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(log.loads.borrow().len(), n);
        // closing the last one leaves a new tab page
        app.say(WEB, &bar("closeTab", &format!(",\"id\":{first}")));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
        app.say(WEB, &bar("newTab", ""));
        app.say(WEB, &bar("newTab", ""));
        app.say(WEB, &bar("closeAll", ""));
        assert_eq!(app.tabs.len(), 1);
    }

    #[test]
    fn too_many_tabs() {
        let (mut app, log) = app();
        for _ in 0..rules::MAX_TABS + 3 {
            app.say(WEB, &bar("newTab", ""));
        }
        assert_eq!(app.tabs.len(), rules::MAX_TABS);
        assert!(last_eval(&log).contains("too many tabs"));
    }

    #[test]
    fn history_is_written_when_a_page_has_loaded() {
        let (mut app, _) = app();
        app.say(WEB, &bar("go", ",\"text\":\"example.com/a\""));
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
        app.say(WEB, &bar("openPage", ",\"page\":\"settings\""));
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
        app.say(WEB, &bar("go", ",\"text\":\"new.example\""));
        // the old page says it has finished, before the new one has started
        app.on_page_load(false, "https://old.example/");
        assert_eq!(app.tabs.active().url, "https://new.example");
        app.on_page_load(true, "https://new.example/");
        app.on_page_load(false, "https://new.example/");
        assert_eq!(app.tabs.active().url, "https://new.example/");
        // reloading the same page still ends
        app.say(WEB, &bar("go", ",\"text\":\"https://new.example/\""));
        app.on_page_load(false, "https://new.example/");
        assert!(!app.loading);
    }

    #[test]
    fn bookmarks() {
        let (mut app, log) = app();
        app.on_page_load(false, "https://example.com/a");
        app.on_title("Example A");
        app.say(WEB, &bar("toggleBookmark", ""));
        assert_eq!(app.state.bookmarks.len(), 1);
        assert_eq!(app.state.bookmarks[0].title, "Example A");
        assert!(last_eval(&log).contains("\"bookmarked\":true"));
        app.say(WEB, &bar("toggleBookmark", ""));
        assert!(app.state.bookmarks.is_empty());
        assert!(last_eval(&log).contains("\"bookmarked\":false"));
        // the browser's own pages are not bookmarked
        app.say(WEB, &bar("openPage", ",\"page\":\"help\""));
        app.say(WEB, &bar("toggleBookmark", ""));
        assert!(app.state.bookmarks.is_empty());
        // the bookmarks page removes one
        app.state.bookmarks.push(Bookmark { title: "x".into(), url: "https://x.example/".into() });
        app.say(PAGE, "{\"cmd\":\"removeBookmark\",\"url\":\"https://x.example/\"}");
        assert!(app.state.bookmarks.is_empty());
    }

    #[test]
    fn the_editor_list_has_recent_searches_and_pages() {
        let (mut app, log) = app();
        app.state.push_history("https://www.google.com/search?q=room+heater", "room heater - Google Search");
        app.state.push_history("https://example.com/news", "Example news");
        app.state.bookmarks.push(Bookmark { title: "Mine".into(), url: "https://mine.example/".into() });
        app.say(PAGE, "{\"cmd\":\"focusBar\"}");
        assert!(last_panel(&log).contains("\"panel\":\"editor\""));
        app.say(WEB, &bar("editor", ""));
        let e = last_panel(&log);
        assert!(e.contains("\"recents\":[\"room heater\"]"));
        assert!(e.contains("{\"t\":\"Mine\",\"u\":\"https://mine.example/\",\"b\":true}"));
        assert!(e.contains("\"u\":\"https://example.com/news\",\"b\":false"));
    }

    #[test]
    fn pages_get_the_state_and_it_says_what_is_missing() {
        let (mut app, log) = app();
        app.say(PAGE, "{\"cmd\":\"getState\"}");
        let e = last_eval(&log);
        // only the browser's own pages can receive it
        assert!(e.starts_with(
            "if(location.origin===\"http://app.localhost\"){window.__recv&&window.__recv({\"type\":\"state\",\"state\":"
        ));
        assert!(e.contains("\"os\":\"android\""));
        assert!(e.contains("\"pw\":{\"addresses\":[],\"err\":null,\"logins\":[],\"never\":[],\"ready\":true}"), "{e}");
        // GitHub's build has auto update switched on (RM_UPDATE_REPO), a build made by hand does not
        assert!(e.contains(&format!("\"enabled\":{}", crate::update::repo().is_some())));
        // what is not done is shown as off, even though the saved settings say on
        app.state.settings.use_translate = true;
        let shown = app.state_json();
        assert!(shown.ends_with("}}"));
        assert!(shown.contains("use_translate\":false") || shown.contains("use_translate: false"));
        // the switch for search suggestions is shown as it is
        app.state.settings.suggest_search = true;
        let shown = app.state_json();
        assert!(shown.contains("suggest_search\":true") || shown.contains("suggest_search: true"));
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
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}");
        assert_eq!(app.state.settings.theme, "Dark");
        assert!(last_eval(&log).contains("\"theme\":\"Dark\""));
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Pink\"}");
        assert_eq!(app.state.settings.theme, "Dark");
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"engine\",\"value\":\"Bing\"}");
        assert_eq!(app.state.settings.engine, "Bing");
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"https_only\",\"value\":false}");
        assert!(!app.state.settings.https_only);
        app.say(WEB, &bar("go", ",\"text\":\"http://example.org\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://example.org");
        app.say(WEB, &bar("go", ",\"text\":\"cats\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.bing.com/search?q=cats");
        // not done yet: not saved, and the person is told
        for key in ["use_translate", "offer_save_passwords", "autofill_passwords", "cookies_3p", "show_downloads_done"]
        {
            let before = app.state.settings.use_translate;
            app.say(PAGE, &format!("{{\"cmd\":\"setSetting\",\"key\":\"{key}\",\"value\":false}}"));
            assert_eq!(app.state.settings.use_translate, before, "{key}");
        }
        app.state.settings.suggest_search = true;
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"suggest_search\",\"value\":false}");
        assert!(!app.state.settings.suggest_search);
        app.state.settings.use_translate = true;
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"use_translate\",\"value\":false}");
        assert!(app.state.settings.use_translate);
        let n = evals(&log);
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"use_translate\",\"value\":false}");
        assert!(log.evals.borrow()[n].contains("\"type\":\"toast\""));
        assert!(log.evals.borrow()[n].contains("That is not in the Rust version"));
        // a setting that does not exist
        app.say(PAGE, "{\"cmd\":\"setSetting\",\"key\":\"restore_tabs\",\"value\":\"x\"}");
        assert!(!app.state.restore_tabs.iter().any(|t| t == "x"));
    }

    fn set(app: &mut App<Log>, key: &str, value: &str) {
        app.say(PAGE, &format!("{{\"cmd\":\"setSetting\",\"key\":\"{key}\",\"value\":{value}}}"));
    }

    #[test]
    fn the_add_on_switches_are_done_and_saved() {
        let (mut app, _) = app();
        // the defaults of the other versions: ads, trackers and pop-ups on, cookie banners and dark pages off
        let c = app.addon_cfg();
        assert!(c.starts_with(
            "{\"live\":true,\"ads\":true,\"trk\":true,\"pop\":true,\"cookies\":false,\"dark\":false,\"claude\":true,\"zoom\":100,\"sites\":{},\"force\":false,"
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
        app.say(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"Example.com\",\"off\":true}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["example.com".to_string()]);
        // an address is cut down to the site, "www." goes, and the same site is not listed twice
        app.say(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"https://www.Example.com/a/b?c\",\"off\":true}");
        app.say(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"news.test\",\"off\":true}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["example.com".to_string(), "news.test".to_string()]);
        let c = app.addon_cfg();
        assert!(c.contains("\"off\":[\"example.com\",\"news.test\",\"login.microsoftonline.com\""));
        // the page gets the new list
        assert!(last_eval(&log).contains("\"addon_off_sites\"") || last_eval(&log).contains("addon_off_sites"));
        app.say(PAGE, "{\"cmd\":\"addonSite\",\"host\":\"example.com\",\"off\":false}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["news.test".to_string()]);
        // not a site: nothing changes and the person is told
        for bad in ["", "a b", "exa\\\"mple.com", "user@example.com", "example.com:8080", "<script>"] {
            let n = evals(&log);
            app.say(PAGE, &format!("{{\"cmd\":\"addonSite\",\"host\":{},\"off\":true}}", rules::json_string(bad)));
            assert_eq!(app.state.settings.addon_off_sites, vec!["news.test".to_string()], "{bad:?}");
            assert!(log.evals.borrow()[n].contains("not a site address"), "{bad:?}");
        }
        // a web page cannot pause anything
        app.say(WEB, "{\"cmd\":\"addonSite\",\"host\":\"evil.test\",\"off\":true}");
        app.say("http://app.localhost.evil.com/", "{\"cmd\":\"addonSite\",\"host\":\"evil.test\",\"off\":true}");
        assert_eq!(app.state.settings.addon_off_sites, vec!["news.test".to_string()]);
        // a name with quotes cannot break out of the script
        app.state.settings.addon_off_sites = vec!["a\"b</script>".to_string()];
        assert!(app.addon_cfg().contains("\\u003c/script>") || !app.addon_cfg().contains("</script>"));
    }

    fn scrolls(log: &Log) -> Vec<String> {
        log.evals.borrow().iter().filter(|e| e.contains("scrollTo")).cloned().collect()
    }

    #[test]
    fn the_browsers_language_is_one_of_the_list() {
        let (mut app, _log) = app();
        app.say(PAGE, r#"{"cmd":"setSetting","key":"ui_language","value":"bn"}"#);
        assert_eq!(app.state.settings.ui_language, "bn");
        app.say(PAGE, r#"{"cmd":"setSetting","key":"ui_language","value":"xx\"}"}"#);
        assert_eq!(app.state.settings.ui_language, "bn");
    }

    #[test]
    fn opening_the_panel_keeps_the_place_on_the_page() {
        let (mut app, _log) = app();
        app.on_page_load(true, WEB);
        app.on_page_load(false, WEB);
        let first = app.tabs.active_id();
        // the panel cannot see the page, so the toolbar in the page says where it is as it asks for the panel
        app.say(WEB, &bar("openPanel", ",\"panel\":\"tabs\",\"y\":640"));
        app.say(WEB, &bar("newTab", ""));
        assert_ne!(app.tabs.active_id(), first);
        assert_eq!(app.tabs.get(first).unwrap().scroll, 640);
    }

    #[test]
    fn a_tab_is_scrolled_back_when_it_is_opened_again() {
        let (mut app, log) = app();
        app.on_page_load(true, WEB);
        app.on_page_load(false, WEB);
        let first = app.tabs.active_id();
        // the person scrolls down, then opens a new tab: the bar tells how far down the page was
        app.say(WEB, &bar("newTab", ",\"y\":700"));
        assert_eq!(app.tabs.get(first).unwrap().scroll, 700);
        let newtab = app.tabs.active_id();
        let blank = "http://app.localhost/newtab";
        app.on_page_load(true, blank);
        app.on_page_load(false, blank);
        // leaving a page of the browser itself records nothing
        app.say(blank, &bar("tab", &format!(",\"id\":{first},\"y\":55")));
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
        app.say(WEB, &bar("newTab", ",\"y\":0"));
        app.say("http://app.localhost/newtab", &bar("tab", &format!(",\"id\":{first}")));
        app.on_page_load(false, WEB);
        assert!(scrolls(&log).is_empty());
        // a typed address after the switch cancels it
        app.say(WEB, &bar("newTab", ",\"y\":300"));
        app.say("http://app.localhost/newtab", &bar("tab", &format!(",\"id\":{first}")));
        app.say(WEB, &bar("go", ",\"text\":\"http://example.org\""));
        app.on_page_load(false, "http://example.org");
        app.on_page_load(false, WEB);
        assert!(scrolls(&log).is_empty());
        // another address finishing is not the page that was asked for
        app.say(WEB, &bar("newTab", ",\"y\":300"));
        app.say("http://app.localhost/newtab", &bar("tab", &format!(",\"id\":{first}")));
        assert!(log.loads.borrow().last().is_some());
        app.on_page_load(false, "https://other.example/");
        assert!(scrolls(&log).is_empty());
        // a made-up number is cut down
        app.say(WEB, &bar("newTab", ",\"y\":99999999999999"));
        assert!(app.tabs.get(first).unwrap().scroll <= rules::MAX_SCROLL);
        // a web page cannot send it: without the secret nothing is read
        let before = app.tabs.get(first).unwrap().scroll;
        app.say(WEB, "{\"cmd\":\"newTab\",\"y\":5}");
        assert_eq!(app.tabs.get(first).unwrap().scroll, before);
    }

    #[test]
    fn languages_and_history_buttons() {
        let (mut app, _) = app();
        app.say(PAGE, "{\"cmd\":\"langAdd\",\"code\":\"bn\"}");
        assert!(app.state.settings.languages.iter().any(|l| l == "bn"));
        app.say(PAGE, "{\"cmd\":\"langRemove\",\"code\":\"bn\"}");
        assert!(!app.state.settings.languages.iter().any(|l| l == "bn"));
        app.state.push_history("https://example.com/", "x");
        app.say(PAGE, "{\"cmd\":\"clearHistory\"}");
        assert!(app.state.history.is_empty());
    }

    #[test]
    fn what_this_version_cannot_do_is_said_and_nothing_is_started() {
        let (mut app, log) = app();
        for c in ["restartUpdate", "downloadDirChange", "restartApp"] {
            let n = evals(&log);
            app.say(PAGE, &format!("{{\"cmd\":\"{c}\"}}"));
            assert_eq!(evals(&log), n + 1, "{c}");
            assert!(last_eval(&log).contains("not in the Rust version"), "{c}");
        }
        // the page asks by itself: no message
        let n = evals(&log);
        app.say(PAGE, "{\"cmd\":\"defaultCheck\"}");
        assert_eq!(evals(&log), n);
        assert!(log.loads.borrow().is_empty());
    }

    #[test]
    fn pages_open_addresses_through_the_same_rules() {
        let (mut app, log) = app();
        app.say(PAGE, "{\"cmd\":\"openUrl\",\"text\":\"https://example.com/z\"}");
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/z");
        app.say(PAGE, "{\"cmd\":\"openUrl\",\"text\":\"about:history\"}");
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/history");
        app.say(PAGE, "{\"cmd\":\"search\",\"text\":\"file:///etc/passwd\"}");
        assert!(log.loads.borrow().last().unwrap().starts_with("https://www.google.com/search?q=file"));
        app.say(PAGE, "{\"cmd\":\"startFresh\"}");
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
    }

    #[test]
    fn single_page_sites_change_their_address() {
        let (mut app, log) = app();
        app.on_page_load(false, "https://example.com/");
        app.say(WEB, &bar("page", ",\"url\":\"https://example.com/feed/2\""));
        assert_eq!(app.tabs.active().url, "https://example.com/feed/2");
        assert!(last_eval(&log).contains("\"url\":\"https://example.com/feed/2\""));
        app.say(WEB, &bar("page", ",\"url\":\"javascript:alert(1)\""));
        assert_eq!(app.tabs.active().url, "https://example.com/feed/2");
    }

    #[test]
    fn tabs_come_back_after_a_restart() {
        let (mut app, _) = app();
        app.say(WEB, &bar("go", ",\"text\":\"example.com/one\""));
        app.say(WEB, &bar("newTab", ""));
        app.say(WEB, &bar("go", ",\"text\":\"example.com/two\""));
        app.say(WEB, &bar("newTab", ""));
        let first = app.tabs.list()[0].id;
        app.say(WEB, &bar("tab", &format!(",\"id\":{first}")));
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

    /// Loads `url` in the tab in front the way the web view reports it.
    fn show(app: &mut App<Log>, url: &str) {
        app.say(WEB, &bar("go", &format!(",\"text\":{}", rules::json_string(url))));
        app.on_page_load(true, url);
        app.on_page_load(false, url);
    }

    fn bar_field(log: &Log, key: &str) -> String {
        // the last answer of the bar, as a value of the key (a crude look is enough for these checks)
        let e = log.evals.borrow().iter().rev().find(|e| e.contains("\"type\":\"bar\"")).cloned().unwrap_or_default();
        let at = e.find(&format!("\"{key}\":")).unwrap_or_else(|| panic!("no {key} in {e}"));
        let rest = &e[at + key.len() + 3..];
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        rest[..end].to_string()
    }

    #[test]
    fn a_private_tab_is_not_written_down() {
        let (mut app, log) = app();
        show(&mut app, "https://example.com/open");
        assert_eq!(app.state.history.len(), 1);
        app.say(WEB, &bar("newPrivateTab", ""));
        assert_eq!(app.tabs.len(), 2);
        assert!(app.tabs.active().private);
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/private");
        assert_eq!(bar_field(&log, "private"), "true");
        show(&mut app, "https://secret.example/page");
        app.on_title("A secret title");
        // not in the history, and the title did not touch the earlier entry
        assert_eq!(app.state.history.len(), 1);
        assert_eq!(app.state.history[0].url, "https://example.com/open");
        // not kept for the next start
        assert!(!app.state.restore_tabs.iter().any(|l| l.contains("secret")));
        assert!(!app.state.restore_tabs.iter().any(|l| l.contains("private")));
        // the tab stays private as it goes from page to page, and the bar says so
        show(&mut app, "https://secret.example/other");
        assert!(app.tabs.active().private);
        assert_eq!(app.state.history.len(), 1);
        // a normal tab is written down again
        app.say(WEB, &bar("newTab", ""));
        assert!(!app.tabs.active().private);
        assert_eq!(bar_field(&log, "private"), "false");
        show(&mut app, "https://example.com/again");
        assert_eq!(app.state.history.len(), 2);
        // and the start page of a private tab cannot be reached by typing
        app.say(WEB, &bar("go", ",\"text\":\"about:private\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/newtab");
        // the bar's tab list says which tabs are private
        let tabs = app.tabs.json();
        assert!(tabs.contains("\"p\":true") && tabs.contains("\"p\":false"));
        // a private tab cannot be put in a group
        let p = app.tabs.list().iter().find(|t| t.private).unwrap().id;
        app.say(WEB, &bar("tab", &format!(",\"id\":{p}")));
        app.say(WEB, &bar("groupNew", ",\"name\":\"x\",\"color\":1"));
        assert!(app.tabs.groups().is_empty());
        assert!(last_eval(&log).contains("cannot be put in a group"));
    }

    #[test]
    fn a_private_tab_is_lost_at_the_next_start() {
        let (mut app, _) = app();
        show(&mut app, "https://example.com/one");
        app.say(WEB, &bar("newPrivateTab", ""));
        show(&mut app, "https://secret.example/");
        let again = App::new(Log::default(), app.state.clone(), TOKEN);
        assert_eq!(again.tabs.len(), 1);
        assert_eq!(again.start_url(), "https://example.com/one");
    }

    #[test]
    fn desktop_site() {
        let (mut app, log) = app();
        // not on the browser's own pages
        app.say(WEB, &bar("toggleDesktop", ""));
        assert!(!app.tabs.active().desktop);
        assert!(last_eval(&log).contains("for web pages"));
        show(&mut app, "https://example.com/a");
        assert_eq!(bar_field(&log, "desktop"), "false");
        let n = log.loads.borrow().len();
        app.say(WEB, &bar("toggleDesktop", ""));
        assert!(app.tabs.active().desktop);
        // the page is loaded again
        assert_eq!(log.loads.borrow().len(), n + 1);
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/a");
        assert_eq!(bar_field(&log, "desktop"), "true");
        let told =
            |log: &Log| log.asks.borrow().iter().rev().find(|a| a.contains("\"desktop\"")).cloned().unwrap_or_default();
        assert!(told(&log).contains("\"on\":true"), "{}", told(&log));
        // it belongs to this tab
        app.say(WEB, &bar("newTab", ""));
        assert!(told(&log).contains("\"on\":false"));
        assert_eq!(bar_field(&log, "desktop"), "false");
        let first = app.tabs.list()[0].id;
        app.say(WEB, &bar("tab", &format!(",\"id\":{first}")));
        assert_eq!(bar_field(&log, "desktop"), "true");
        // and goes on when this tab goes to another site
        show(&mut app, "https://other.example/");
        assert_eq!(bar_field(&log, "desktop"), "true");
        // a browser page is never shown as a desktop page
        app.say(WEB, &bar("openPage", ",\"page\":\"settings\""));
        assert_eq!(bar_field(&log, "desktop"), "false");
        // off again
        show(&mut app, "https://other.example/");
        app.say(WEB, &bar("toggleDesktop", ""));
        assert!(!app.tabs.active().desktop);
        assert!(last_eval(&log).contains("\"desktop\":false") || bar_field(&log, "desktop") == "false");
        // not kept for the next start
        let again = App::new(Log::default(), app.state.clone(), TOKEN);
        assert!(again.tabs.list().iter().all(|t| !t.desktop));
    }

    #[test]
    fn pausing_the_add_ons_from_the_menu() {
        let (mut app, log) = app();
        // nothing to pause on a browser page
        assert_eq!(bar_field(&log_after(&mut app), "site"), "null");
        app.say(WEB, &bar("toggleSite", ""));
        assert!(app.state.settings.addon_off_sites.is_empty());
        assert!(last_eval(&log).contains("do not run on this page"));
        show(&mut app, "https://www.News.Example.com:8443/a");
        // a port is cut off, "www." too
        assert_eq!(bar_field(&log, "site"), "\"news.example.com\"");
        assert_eq!(bar_field(&log, "paused"), "false");
        let n = log.loads.borrow().len();
        app.say(WEB, &bar("toggleSite", ""));
        assert_eq!(app.state.settings.addon_off_sites, vec!["news.example.com".to_string()]);
        assert_eq!(bar_field(&log, "paused"), "true");
        assert_eq!(log.loads.borrow().len(), n + 1); // the page is loaded again
        assert!(log.evals.borrow().iter().any(|e| e.contains("Add-ons are paused on news.example.com")));
        // the pages of the browser see the list
        assert!(app.addon_cfg().contains("\"off\":[\"news.example.com\""));
        // back on
        app.say(WEB, &bar("toggleSite", ""));
        assert!(app.state.settings.addon_off_sites.is_empty());
        assert_eq!(bar_field(&log, "paused"), "false");
        assert!(log.evals.borrow().iter().any(|e| e.contains("Add-ons are back on for news.example.com")));
        // sign-in pages have no add-ons, so there is nothing to pause
        show(&mut app, "https://login.microsoftonline.com/x");
        assert_eq!(bar_field(&log, "site"), "null");
        app.say(WEB, &bar("toggleSite", ""));
        assert!(app.state.settings.addon_off_sites.is_empty());
        // an address that is not a site name
        show(&mut app, "https://192.168.0.1/");
        assert_eq!(bar_field(&log, "site"), "\"192.168.0.1\"");
        // the list stops growing at 200 sites
        show(&mut app, "https://one.example/");
        app.state.settings.addon_off_sites = (0..200).map(|i| format!("s{i}.test")).collect();
        app.say(WEB, &bar("toggleSite", ""));
        assert_eq!(app.state.settings.addon_off_sites.len(), 200);
        assert!(!app.state.settings.addon_off_sites.iter().any(|x| x == "one.example"));
        assert!(last_eval(&log).contains("Too many sites"));
    }

    /// The log of an app that has just said something to its bar.
    fn log_after(app: &mut App<Log>) -> Log {
        let log = Log::default();
        let host = Log { evals: log.evals.clone(), loads: log.loads.clone(), ..Log::default() };
        let mut fresh = App::new(host, app.state.clone(), TOKEN);
        fresh.say(WEB, &bar("barInit", ",\"url\":\"http://app.localhost/newtab\",\"title\":\"\""));
        log
    }

    #[test]
    fn tab_groups_from_the_menu() {
        let (mut app, log) = app();
        show(&mut app, "https://a.example/");
        app.say(WEB, &bar("newTab", ""));
        show(&mut app, "https://b.example/");
        app.say(WEB, &bar("newTab", ""));
        show(&mut app, "https://c.example/");
        let ids: Vec<u32> = app.tabs.list().iter().map(|t| t.id).collect();
        // the tab in front (c) goes in a new group
        app.say(WEB, &bar("groupNew", ",\"name\":\"  Reading   list \",\"color\":4"));
        assert_eq!(app.tabs.groups().len(), 1);
        assert_eq!(app.tabs.groups()[0].name, "Reading list");
        assert_eq!(app.tabs.groups()[0].color, 4);
        assert_eq!(app.tabs.get(ids[2]).unwrap().group, app.tabs.groups()[0].id);
        let e = last_panel(&log);
        assert!(e.contains("\"groups\":[{\"id\":1,\"name\":\"Reading list\",\"color\":4}]"), "{e}");
        // another tab joins it
        app.say(WEB, &bar("tab", &format!(",\"id\":{}", ids[0])));
        let g = app.tabs.groups()[0].id;
        app.say(WEB, &bar("groupAdd", &format!(",\"group\":{g}")));
        assert_eq!(app.tabs.get(ids[0]).unwrap().group, g);
        // they sit side by side
        let order: Vec<u32> = app.tabs.list().iter().map(|t| t.id).collect();
        assert_eq!(order, vec![ids[1], ids[2], ids[0]]);
        // a group that is not there changes nothing
        app.say(WEB, &bar("groupAdd", ",\"group\":99"));
        app.say(WEB, &bar("groupEdit", ",\"group\":99,\"name\":\"x\""));
        app.say(WEB, &bar("groupUngroup", ",\"group\":99"));
        assert_eq!(app.tabs.groups().len(), 1);
        // rename and recolour
        app.say(WEB, &bar("groupEdit", &format!(",\"group\":{g},\"name\":\"Later\",\"color\":2")));
        assert_eq!((app.tabs.groups()[0].name.clone(), app.tabs.groups()[0].color), ("Later".to_string(), 2));
        // the groups are kept for the next start
        let again = App::new(Log::default(), app.state.clone(), TOKEN);
        assert_eq!(again.tabs.groups().len(), 1);
        assert_eq!(again.tabs.groups()[0].name, "Later");
        assert_eq!(again.tabs.list().iter().filter(|t| t.group != 0).count(), 2);
        // take the tab out
        app.say(WEB, &bar("groupRemove", ""));
        assert_eq!(app.tabs.get(ids[0]).unwrap().group, 0);
        assert_eq!(app.tabs.groups().len(), 1);
        // dissolve the group
        app.say(WEB, &bar("groupUngroup", &format!(",\"group\":{g}")));
        assert!(app.tabs.groups().is_empty());
        assert!(app.tabs.list().iter().all(|t| t.group == 0));
        let again = App::new(Log::default(), app.state.clone(), TOKEN);
        assert!(again.tabs.groups().is_empty());
        // junk
        app.say(WEB, &bar("groupNew", ",\"name\":7,\"color\":\"red\""));
        assert_eq!(app.tabs.groups().len(), 1);
        assert_eq!(app.tabs.groups()[0].color, 0);
        // a web page without the secret cannot do any of this
        let before = app.tabs.groups().len();
        app.say(WEB, "{\"cmd\":\"groupUngroup\",\"group\":2}");
        app.say(WEB, "{\"cmd\":\"newPrivateTab\"}");
        app.say(WEB, "{\"cmd\":\"toggleDesktop\"}");
        app.say(WEB, "{\"cmd\":\"toggleSite\"}");
        app.say(WEB, "{\"cmd\":\"translate\",\"code\":\"bn\"}");
        assert_eq!(app.tabs.groups().len(), before);
        assert!(app.tabs.list().iter().all(|t| !t.private && !t.desktop));
    }

    #[test]
    fn translating_a_page() {
        let (mut app, log) = app();
        // nothing to translate on a browser page
        app.say(WEB, &bar("translate", ",\"code\":\"bn\""));
        assert!(last_eval(&log).contains("Only web pages can be translated"));
        show(&mut app, "https://www.example.com/news/a?id=7");
        assert_eq!(bar_field(&log, "translated"), "false");
        // text a page sends by itself, with no translation asked for, goes nowhere
        let batch = |run: u32| format!("rmtx:{{\"pid\":\"p1\",\"run\":{run},\"id\":1,\"q\":[\"Hello\"]}}");
        app.say(WEB, &batch(app.tr.run));
        assert_eq!(log.jobs.borrow().len(), 0);
        let loads = log.loads.borrow().len();
        app.say(WEB, &bar("translate", ",\"code\":\"bn\""));
        let run = app.tr.run;
        // the script goes into the page and is started; the page is not left
        assert!(log
            .evals
            .borrow()
            .iter()
            .any(|e| e.contains("__rmTr") && e.ends_with(&format!("start({run},\"bn\");"))));
        assert_eq!(log.loads.borrow().len(), loads);
        assert_eq!(bar_field(&log, "translated"), "true");
        // its text is asked for
        app.say(WEB, &batch(run));
        assert_eq!(log.jobs.borrow().len(), 1);
        // an old number and a browser page are not listened to
        app.say(WEB, &batch(run.wrapping_sub(1)));
        app.say("http://app.localhost/newtab", &batch(run));
        assert_eq!(log.jobs.borrow().len(), 1);
        // the answer goes back into the page
        app.on_done(backup::Done::Translated { run, id: 1, out: vec!["h\u{e9}llo \"x\"".into()] });
        assert_eq!(last_eval(&log), format!("window.__rmTr&&window.__rmTr.done({run},1,[\"h\u{e9}llo \\\"x\\\"\"])"));
        app.say(WEB, &format!("rmts:{{\"pid\":\"p1\",\"run\":{run},\"s\":\"idle\"}}"));
        assert_eq!(app.tr.phase, translate::Phase::Done);
        // back to the original, where it is
        app.say(WEB, &bar("showOriginal", ""));
        assert!(log.evals.borrow().iter().any(|e| e.contains(&format!("restore({})", run + 1))));
        assert_eq!(bar_field(&log, "translated"), "false");
        assert_eq!(log.loads.borrow().len(), loads);
        // a late answer is dropped
        let n = log.evals.borrow().len();
        app.on_done(backup::Done::Translated { run, id: 1, out: vec!["x".into()] });
        assert_eq!(log.evals.borrow().len(), n);
        // failing says why and puts the page back
        app.say(WEB, &bar("translate", ",\"code\":\"he\""));
        let run = app.tr.run;
        app.on_done(backup::Done::TranslateFailed { run, error: "Could not reach Google Translate.".into() });
        let evals = log.evals.borrow().join("\n");
        assert!(evals.contains(&format!("fail({run})")) && evals.contains("Could not reach"));
        assert_eq!(bar_field(&log, "translated"), "false");
        // another page: the translation is forgotten
        app.say(WEB, &bar("translate", ",\"code\":\"bn\""));
        show(&mut app, "https://other.example/");
        assert_eq!(bar_field(&log, "translated"), "false");
        // a language that is not on the list, and codes that try to add to the script
        let n = log.evals.borrow().len();
        for bad in ["", "xx", "bn&x=1", "../..", "bn\");alert(1)//", "<b>"] {
            app.say(WEB, &bar("translate", &format!(",\"code\":{}", rules::json_string(bad))));
        }
        assert!(log.evals.borrow().iter().skip(n).all(|e| !e.contains("__rmTr.start(")));
        assert_eq!(app.tr.phase, translate::Phase::Idle);
        // pages of the local network are not sent to Google
        show(&mut app, "http://192.168.0.1/");
        app.say(WEB, &bar("translate", ",\"code\":\"bn\""));
        assert!(last_eval(&log).contains("public web"));
        // a page left by an earlier version at Google's translation address still goes back to its own
        show(&mut app, "https://www-example-com.translate.goog/a?_x_tr_tl=bn");
        app.say(WEB, &bar("showOriginal", ""));
        assert_eq!(log.loads.borrow().last().unwrap(), "https://www.example.com/a");
    }
    #[test]
    fn the_list_of_languages_for_the_translate_panel() {
        let (mut app, log) = app();
        app.state.settings.languages = vec!["bn-BD".to_string(), "en-US".to_string(), "en".to_string()];
        app.say(WEB, &bar("translatePanel", ""));
        let e = last_panel(&log);
        assert!(e.contains("\"type\":\"langs\""));
        // the preferred languages first, without doubles
        assert!(
            e.contains("\"mine\":[{\"c\":\"bn\",\"n\":\"Bangla\"},{\"c\":\"en\",\"n\":\"English\"}]")
                || e.contains("\"mine\":[{\"c\":\"bn\""),
            "{e}"
        );
        assert_eq!(e.matches("\"mine\":[{\"c\":\"bn\"").count(), 1);
        assert!(e.contains("\"target\":\"bn\""));
        // all of them, and none with a region
        assert!(e.contains("\"all\":[{"));
        assert!(!e.contains("\"c\":\"en-US\""));
        // the chosen target
        app.state.settings.translate_target = "fr".to_string();
        app.say(WEB, &bar("translatePanel", ""));
        assert!(last_panel(&log).contains("\"target\":\"fr\""));
    }

    #[test]
    fn what_the_menu_needs_to_know_about_the_page() {
        let (mut app, log) = app();
        app.say(WEB, &bar("barInit", ",\"url\":\"http://app.localhost/newtab\",\"title\":\"\""));
        assert_eq!(bar_field(&log, "web"), "false");
        show(&mut app, "https://example.com/a");
        assert_eq!(bar_field(&log, "web"), "true");
        app.say(WEB, &bar("openPage", ",\"page\":\"settings#extensions\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/settings#extensions");
        assert_eq!(bar_field(&log, "web"), "false");
        app.say(WEB, &bar("openPage", ",\"page\":\"settings#privacy\""));
        assert_eq!(log.loads.borrow().last().unwrap(), "http://app.localhost/settings#privacy");
    }

    #[test]
    fn the_pages_know_this_is_the_rust_version() {
        let (app, _) = app();
        assert!(app.state_json().contains("\"rustPhone\":true"));
    }

    #[test]
    fn a_web_page_gets_no_saved_things_and_cannot_run_the_panels_commands() {
        let (mut app, log) = app();
        app.state.push_history("https://secret-history.example/", "x");
        app.state.bookmarks.push(Bookmark { title: "b".into(), url: "https://secret-bookmark.example/".into() });
        show(&mut app, "https://secret-tab.example/");
        app.say(WEB, &bar("newTab", ""));
        show(&mut app, "https://example.com/a");
        let tabs = app.tabs.list().len();
        log.evals.borrow_mut().clear();
        log.asks.borrow_mut().clear();
        // what the toolbar in a page may say, with the secret: none of it brings anything saved
        app.on_ipc(WEB, &bar("barInit", ""));
        app.on_ipc(WEB, &bar("openPanel", ",\"panel\":\"tabs\""));
        app.on_ipc(WEB, &bar("openPanel", ",\"panel\":\"editor\""));
        // and what it may not
        for cmd in ["editor", "typed", "tab", "closeTab", "closeAll", "openPage", "toggleSite", "translatePanel"] {
            app.on_ipc(WEB, &bar(cmd, ",\"id\":1,\"page\":\"settings\""));
        }
        assert_eq!(app.tabs.list().len(), tabs);
        let seen = log.evals.borrow().join("\n");
        assert!(!seen.contains("secret-"), "{seen}");
        assert!(last_panel(&log).contains("\"panel\":\"editor\""));
    }

    #[test]
    fn the_address_alone_does_not_make_a_message_the_browsers_own() {
        let (mut app, _log) = app();
        let theme = app.state.settings.theme.clone();
        let msg = "{\"cmd\":\"setSetting\",\"key\":\"theme\",\"value\":\"Dark\"}";
        app.on_ipc(PAGE, msg);
        app.on_ipc(PAGE, &msg.replace('}', ",\"pt\":\"guess\"}"));
        assert_eq!(app.state.settings.theme, theme);
        app.say(PAGE, msg);
        assert_eq!(app.state.settings.theme, "Dark");
    }

    #[test]
    fn the_panel_opens_over_the_page_and_closes_again() {
        let (mut app, log) = app();
        show(&mut app, "https://example.com/a");
        app.say(WEB, &bar("openPanel", ",\"panel\":\"menu\",\"back\":true,\"y\":40"));
        assert_eq!(app.tabs.active().scroll, 40);
        assert!(last_panel(&log).contains("\"back\":true"));
        app.say(WEB, &bar("pageDo", ",\"what\":\"find\""));
        assert!(last_eval(&log).contains("\"what\":\"find\""));
        assert!(log.asks.borrow().iter().any(|a| a.contains("keyboard")));
        // the box of Find in page takes the place of the top bar until it is closed
        let toolbar = |hide: &str| format!("\"hide\":{hide}");
        assert!(log.asks.borrow().iter().any(|a| a.contains("toolbar") && a.contains(&toolbar("true"))));
        app.on_ipc(WEB, &bar("findDone", ""));
        assert!(log.asks.borrow().last().unwrap().contains(&toolbar("false")));
        // closed, it is the top bar: it is told how things stand, but not which tabs there are
        app.on_ipc(WEB, &bar("barInit", ""));
        assert!(last_panel(&log).contains("\"count\":"));
        assert!(!last_panel(&log).contains("\"tabs\":["));
    }
}
