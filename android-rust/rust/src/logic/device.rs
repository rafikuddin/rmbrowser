//! What the phone tells the browser (through `Bridge.java`) and what the browser asks of the phone: links from other
//! apps, the default browser, downloads and what websites may use. The rules are here; Java only makes Android's calls.

use super::backup::Done;
use super::{web, App, Host};
use crate::ask;
use crate::rules;
use crate::state::{self, DownloadItem};
use crate::translate;
use serde_json::{json, Value};

/// The things a website can ask for, in the order the pages list them.
pub const PERMS: [&str; 3] = ["location", "camera", "microphone"];
const ASK: u8 = 0;
const ALLOW: u8 = 1;
const BLOCK: u8 = 2;
const MAX_SITES: usize = 500;
const MAX_DOWNLOADS: usize = 200;

/// A website's question that the person is being asked about.
pub struct Ask {
    id: u64,
    site: String,
    perms: Vec<usize>,
}

/// "wants to use your camera and use your microphone"
fn wants(perms: &[usize]) -> String {
    let words: Vec<&str> =
        perms.iter().map(|p| ["know where you are", "use your camera", "use your microphone"][*p]).collect();
    words.join(" and ")
}

impl<H: Host> App<H> {
    /// Sends one request to the phone.
    pub(super) fn phone(&self, msg: Value) {
        self.host.android(&msg.to_string());
    }

    /// The web view exists: the phone may now send what it kept back (a link that started the app, say).
    pub fn start_phone(&mut self) {
        self.phone(json!({ "do": "ready" }));
        // "Desktop site" for new tabs: the first page was asked for before the phone could be told
        if self.tabs.active().desktop && super::web(&self.tabs.active().url) {
            let url = self.tabs.active().url.clone();
            self.begin_load(&url);
        }
        self.cookies_sent = None;
        self.sync_cookies();
    }

    /// Something happened on the phone's side. Only `Bridge.java` can send this: no page can.
    pub fn on_android(&mut self, body: &str) {
        let v: Value = match serde_json::from_str(body) {
            Ok(v) => v,
            Err(_) => return,
        };
        let id = v["id"].as_u64().unwrap_or(0);
        match v["ev"].as_str().unwrap_or("") {
            "open" => self.open_link(v["url"].as_str().unwrap_or("")),
            "panel" => self.on_panel(v["body"].as_str().unwrap_or("")),
            "default" => {
                self.default_browser = v["is"].as_bool().unwrap_or(false);
                self.push_bar();
                self.push_state(); // Settings, if that is the page in front
            }
            "key" => self.vault_key(&v),
            "device" => {
                // the phone's model, so backups can be told apart
                let name: String =
                    v["name"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect();
                if !name.trim().is_empty() && self.state.device_name == "This device" {
                    self.state.device_name = name.trim().to_string();
                    self.state.save();
                }
            }
            "web" => self.web_message(&v),
            "resume" => self.resumed(),
            "hidden" => self.hidden(),
            "netFree" => self.net_free(),
            "installBlocked" => self.install_blocked(v["message"].as_str().unwrap_or("")),
            "spoken" => {
                // only the piece's number and how it went: the bar decides what comes next
                let result = match v["result"].as_str() {
                    Some("done") => "done",
                    Some("novoice") => "novoice",
                    _ => "failed",
                };
                self.send_bar(&format!("{{\"type\":\"spoken\",\"id\":{id},\"result\":\"{result}\"}}"));
            }
            "heard" => {
                // what voice search understood: searched for, or opened when it is an address
                let text: String = v["text"].as_str().unwrap_or("").chars().take(500).collect();
                let s = &self.state.settings;
                if let Some(url) = rules::resolve(&text, &s.engine, s.https_only) {
                    self.navigate(&url);
                }
            }
            "pick" => self.suggestion_picked(&v),
            "suggestClosed" => self.hide_suggestions(),
            "saveAnswer" => self.save_answer(&v),
            "toast" => self.toast(v["text"].as_str().unwrap_or("")),
            "videoStream" => self.video_stream(&v),
            "siteCookies" => self.site_cookies(&v),
            "pageText" => self.page_text(&v),
            "selection" => self.selection(v["what"].as_str().unwrap_or("")),
            "download" => self.download_started(v["name"].as_str().unwrap_or(""), v["id"].as_i64().unwrap_or(0)),
            "downloadDone" => self.download_done(v["name"].as_str().unwrap_or(""), v["ok"].as_bool().unwrap_or(false)),
            "perm" => {
                let kinds: Vec<usize> = v["kinds"]
                    .as_array()
                    .map(|a| {
                        let mut out: Vec<usize> =
                            a.iter().filter_map(|k| PERMS.iter().position(|p| Some(*p) == k.as_str())).collect();
                        out.sort_unstable();
                        out.dedup();
                        out
                    })
                    .unwrap_or_default();
                self.perm_asked(id, v["origin"].as_str().unwrap_or(""), kinds);
            }
            "permAnswer" => self.perm_answered(id, v["allow"].as_bool(), v["remember"].as_bool().unwrap_or(false)),
            "permCancel" => {
                if self.ask.as_ref().map(|a| a.id) == Some(id) {
                    self.ask = None;
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ links from other apps

    fn open_link(&mut self, url: &str) {
        if !web(url) {
            return;
        }
        if self.panel_open {
            self.close_panel();
        }
        let tab = self.tabs.active();
        let empty = tab.url == rules::internal("newtab") && !tab.private;
        if !empty {
            let before = self.tabs.active_id();
            self.new_tab();
            if self.tabs.active_id() == before {
                return; // too many tabs: new_tab has said so
            }
        }
        self.navigate(url);
    }

    // ------------------------------------------------------------ downloads

    /// A row of the Ask Claude panel: the phone reads the page's text, or the chat just opens.
    pub(super) fn ask_claude(&mut self, kind: &str) {
        self.close_panel();
        if kind == "open" {
            self.open_claude();
        } else if ask::Kind::parse(kind).is_some() && web(&self.tabs.active().url) {
            self.phone(json!({ "do": "pageText", "kind": kind, "js": ask::SCRIPT }));
        }
    }

    /// An action of the selection bar: the phone reads what is selected and answers with pageText.
    fn selection(&mut self, what: &str) {
        if matches!(what, "claude" | "search" | "translate" | "link") && web(&self.tabs.active().url) {
            self.phone(json!({ "do": "pageText", "kind": format!("sel:{what}"), "js": ask::SCRIPT }));
        }
    }

    /// The selection the page answered with, and the action that was chosen for it.
    fn selection_text(&mut self, what: &str, answer: &str) {
        let v: Value = serde_json::from_str(answer).unwrap_or(Value::Null);
        let text = v["s"].as_str().unwrap_or("").trim().to_string();
        if text.is_empty() {
            self.toast("Nothing is selected.");
            return;
        }
        let private = self.tabs.active().private;
        let s = &self.state.settings;
        let lang = translate::target(&s.translate_target, &s.languages);
        let to = match what {
            "claude" => {
                if let Ok(message) = ask::prompt(ask::Kind::About, answer, &lang) {
                    self.phone(json!({ "do": "copyText", "text": message }));
                    self.open_claude();
                    self.toast("Copied. Press and hold in Claude's box, then paste.");
                }
                return;
            }
            "link" => {
                let link = ask::highlight_link(&self.tabs.active().url, &text);
                self.phone(json!({ "do": "copyText", "text": link }));
                self.toast("Link copied.");
                return;
            }
            "search" => rules::search_url(&text.chars().take(300).collect::<String>(), &s.engine),
            "translate" => ask::translate_link(&text, translate::google_code(&lang).as_deref().unwrap_or("en")),
            _ => None,
        };
        let Some(to) = to else { return };
        if private {
            self.new_private_tab();
        } else {
            self.new_tab();
        }
        self.navigate(&to);
    }

    fn page_text(&mut self, v: &Value) {
        if let Some(what) = v["kind"].as_str().and_then(|k| k.strip_prefix("sel:")) {
            return self.selection_text(what, v["answer"].as_str().unwrap_or(""));
        }
        let Some(kind) = v["kind"].as_str().and_then(ask::Kind::parse) else { return };
        let s = &self.state.settings;
        let lang = translate::target(&s.translate_target, &s.languages);
        match ask::prompt(kind, v["answer"].as_str().unwrap_or(""), &lang) {
            Ok(text) => {
                self.phone(json!({ "do": "copyText", "text": text }));
                self.open_claude();
                self.toast("Copied. Press and hold in Claude's box, then paste.");
            }
            Err(why) => self.toast(why),
        }
    }

    fn open_claude(&mut self) {
        self.new_tab();
        self.navigate(ask::URL);
    }

    /// A video that streams in pieces. Java has added where the app may write and the cookies of the site; the
    /// pieces are fetched and joined on a thread of their own (see video.rs and hls.rs).
    fn video_stream(&mut self, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let Some(wanted) = crate::videolink::parse(&s("ask")) else { return };
        let (dir, cookie) = (s("dir"), s("cookie"));
        if dir.is_empty() {
            return;
        }
        self.host.spawn(Box::new(move |tell| {
            let dir = std::path::PathBuf::from(dir).join("video");
            // what an earlier run left half done
            if let Ok(old) = std::fs::read_dir(&dir) {
                for f in old.flatten() {
                    let stale = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
                    if stale.is_some_and(|age| age.as_secs() > 24 * 3600) {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
            }
            let _ = std::fs::create_dir_all(&dir);
            let started = crate::video::blocking(0, &wanted, &cookie, &|note| match note {
                crate::video::Note::Found(_, _, name, answer) => {
                    let _ = answer.send(Some(crate::video::place(&dir, &name)));
                    tell(Done::VideoFound { name });
                }
                crate::video::Note::Refused(_, why) => tell(Done::VideoRefused {
                    why: match why {
                        crate::hls::Why::Protected => "protected",
                        crate::hls::Why::Live => "live",
                        crate::hls::Why::SeparateSound => "streamed",
                        crate::hls::Why::Failed => "failed",
                    },
                }),
                // only computers ask where to save it
                crate::video::Note::Placed(..) => {}
                crate::video::Note::Done(_, _, path, ok) => {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("video.ts").to_string();
                    tell(Done::VideoSaved { path: path.to_string_lossy().into_owned(), name, ok });
                }
            });
            if !started {
                tell(Done::VideoRefused { why: "failed" });
            }
        }));
    }

    pub(super) fn download_started(&mut self, name: &str, phone_id: i64) {
        if name.is_empty() {
            return;
        }
        // the file lands in Downloads either way, but a private tab keeps no list of it
        if !self.tabs.active().private {
            self.state.downloads.insert(
                0,
                DownloadItem {
                    op: 0,
                    paused: false,
                    name: name.to_string(),
                    time: state::now_iso(),
                    folder: "Downloads".to_string(),
                    status: "downloading".to_string(),
                    removed: false,
                    phone_id,
                },
            );
            self.state.downloads.truncate(MAX_DOWNLOADS);
            self.state.save();
        }
        self.toast(&format!("Downloading {name}"));
        self.refresh_page();
    }

    pub(super) fn download_done(&mut self, name: &str, ok: bool) {
        // the oldest one of that name that is still running
        if let Some(d) = self.state.downloads.iter_mut().rev().find(|d| d.name == name && d.status == "downloading") {
            d.status = if ok { "done" } else { "failed" }.to_string();
            self.state.save();
            self.refresh_page();
            if !ok {
                self.toast(&format!("Download failed: {name}"));
            }
        }
    }

    /// "Open file" on the Downloads page. The page names an entry by name, folder and time; what is opened comes from
    /// the saved entry.
    pub(super) fn download_open(&mut self, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or("");
        let found = self.state.downloads.iter().find(|d| {
            d.name == s("name") && d.folder == s("folder") && d.time == s("time") && !d.removed && d.status == "done"
        });
        if let Some(d) = found {
            self.phone(json!({ "do": "downloadOpen", "id": d.phone_id, "name": d.name }));
        }
    }

    /// Draws the browser's own page again with what changed. A web page is left alone.
    pub(super) fn refresh_page(&self) {
        if rules::is_internal(&self.tabs.active().url) {
            self.push_state();
        }
    }

    // ------------------------------------------------------------ what websites may use

    fn perm_default_blocked(&self, perm: usize) -> bool {
        let s = &self.state.settings;
        [&s.perm_location, &s.perm_camera, &s.perm_microphone][perm] == "block"
    }

    fn answer(&self, id: u64, allow: bool) {
        self.phone(json!({ "do": "permResult", "id": id, "allow": allow }));
    }

    /// A page asks to use something of the phone. Only the page in front, only over https, one question at a time.
    fn perm_asked(&mut self, id: u64, origin: &str, perms: Vec<usize>) {
        let page = self.tabs.active().url.clone();
        let site = if page.starts_with("https://") && origin.starts_with("https://") && web(&page) {
            state::clean_site(rules::host_of(&page).split(':').next().unwrap_or(""))
        } else {
            None
        };
        let site = match site {
            Some(s) if !perms.is_empty() && self.ask.is_none() => s,
            _ => return self.answer(id, false),
        };
        let saved = self.state.settings.site_perms.get(&site).copied().unwrap_or([ASK; 3]);
        let mut open = vec![];
        for p in &perms {
            match saved[*p] {
                ALLOW => {}
                BLOCK => return self.answer(id, false),
                _ if self.perm_default_blocked(*p) => return self.answer(id, false),
                _ => open.push(*p),
            }
        }
        if open.is_empty() {
            return self.answer(id, true);
        }
        let text = format!("{site} wants to {}.", wants(&open));
        let private = self.tabs.active().private;
        self.ask = Some(Ask { id, site, perms: open });
        self.phone(json!({ "do": "permAsk", "id": id, "text": text, "remember": !private }));
    }

    /// `allow` is None when the person closed the question without choosing: no, and nothing is remembered.
    fn perm_answered(&mut self, id: u64, allow: Option<bool>, remember: bool) {
        if self.ask.as_ref().map(|a| a.id) != Some(id) {
            return;
        }
        let ask = match self.ask.take() {
            Some(a) => a,
            None => return,
        };
        if let Some(yes) = allow {
            if remember && !self.tabs.active().private {
                for p in &ask.perms {
                    self.set_site_perm(&ask.site, *p, if yes { ALLOW } else { BLOCK });
                }
                self.state.save();
            }
        }
        self.answer(id, allow == Some(true));
    }

    fn set_site_perm(&mut self, site: &str, perm: usize, value: u8) {
        let map = &mut self.state.settings.site_perms;
        if !map.contains_key(site) && (value == ASK || map.len() >= MAX_SITES) {
            return;
        }
        let e = map.entry(site.to_string()).or_insert([ASK; 3]);
        e[perm] = value;
        if *e == [ASK; 3] {
            map.remove(site);
        }
    }

    /// The buttons of Settings, Site settings.
    pub(super) fn site_command(&mut self, cmd: &str, v: &Value) {
        let site = state::clean_site(v["site"].as_str().unwrap_or(""));
        match cmd {
            "sitePerm" => {
                let perm = PERMS.iter().position(|p| Some(*p) == v["perm"].as_str());
                let value = ["ask", "allow", "block"].iter().position(|w| Some(*w) == v["value"].as_str());
                if let (Some(site), Some(p), Some(w)) = (site, perm, value) {
                    self.set_site_perm(&site, p, w as u8);
                }
            }
            "siteReset" => {
                if let Some(site) = site {
                    self.state.settings.site_perms.remove(&site);
                }
            }
            _ => self.state.settings.site_perms.clear(),
        }
        self.state.save();
        self.push_state();
    }

    /// The web view's third-party cookie switch follows the setting ("incognito": blocked in private tabs only).
    pub(super) fn sync_cookies(&mut self) {
        let allow = match self.state.settings.cookies_3p.as_str() {
            "allow" => true,
            "incognito" => !self.tabs.active().private,
            _ => false,
        };
        if self.cookies_sent != Some(allow) {
            self.cookies_sent = Some(allow);
            self.phone(json!({ "do": "cookies", "allow": allow }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, bar, Log, WEB};
    use super::*;

    fn asked(log: &Log) -> Vec<Value> {
        log.asks.borrow().iter().map(|s| serde_json::from_str(s).unwrap()).collect()
    }

    fn last(log: &Log) -> Value {
        asked(log).pop().unwrap_or(Value::Null)
    }

    fn on_web(app: &mut App<Log>, url: &str) {
        app.on_android(&json!({"ev": "open", "url": url}).to_string());
        app.on_page_load(true, url);
        app.on_page_load(false, url);
    }

    fn perm(app: &mut App<Log>, id: u64, origin: &str, kinds: &[&str]) {
        app.on_android(&json!({"ev": "perm", "id": id, "origin": origin, "kinds": kinds}).to_string());
    }

    #[test]
    fn ask_claude_reads_the_page_copies_the_message_and_opens_the_chat() {
        let (mut app, log) = app();
        on_web(&mut app, WEB);
        app.say(WEB, &bar("askClaude", r#","kind":"summarise""#));
        assert_eq!(last(&log)["do"], "pageText");
        let answer = json!({"t": "Story", "u": WEB, "s": "", "b": "Once upon a time"}).to_string();
        app.on_android(&json!({"ev": "pageText", "kind": "summarise", "answer": answer}).to_string());
        let copied = asked(&log).into_iter().find(|a| a["do"] == "copyText").unwrap();
        assert!(copied["text"].as_str().unwrap().contains("Once upon a time"));
        assert_eq!(app.tabs.active().url, "https://claude.ai/new");
    }

    #[test]
    fn the_selection_bar_searches_and_links_what_is_selected() {
        let (mut app, log) = app();
        on_web(&mut app, WEB);
        app.on_android(r#"{"ev":"selection","what":"link"}"#);
        assert_eq!(last(&log)["kind"], "sel:link");
        let answer = json!({"t": "A", "u": WEB, "s": "two words", "b": "two words"}).to_string();
        app.on_android(&json!({"ev": "pageText", "kind": "sel:link", "answer": answer}).to_string());
        let copied = asked(&log).into_iter().find(|a| a["do"] == "copyText").unwrap();
        assert_eq!(copied["text"], "https://example.com/a#:~:text=two%20words");
        app.on_android(&json!({"ev": "pageText", "kind": "sel:search", "answer": answer}).to_string());
        assert!(app.tabs.active().url.contains("two+words") && app.tabs.len() == 2);
    }

    #[test]
    fn a_tab_gets_the_logo_of_its_site_only() {
        let (mut app, log) = app();
        on_web(&mut app, WEB);
        app.say(WEB, r#"rmico:["https://example.com/favicon.ico"]"#);
        assert_eq!(log.jobs.borrow().len(), 1);
        app.say(WEB, r#"rmico:["https://example.com/favicon.ico"]"#);
        app.say("https://other.test/", r#"rmico:["https://other.test/favicon.ico"]"#);
        assert_eq!(log.jobs.borrow().len(), 1);
        let tab = app.tabs.active().id;
        let asked = r#"rmico:["https://example.com/favicon.ico"]"#.to_string();
        app.on_done(super::Done::Icon { tab, asked, icon: "data:image/png;base64,AA".into() });
        assert!(app.icons.get(&tab).is_some_and(|i| i.2.ends_with("AA")));
    }

    #[test]
    fn a_link_from_another_app_opens() {
        let (mut app, log) = app();
        app.on_android(r#"{"ev":"open","url":"https://example.com/x"}"#);
        assert_eq!(app.tabs.len(), 1); // the empty new tab page is used
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/x");
        app.on_android(r#"{"ev":"open","url":"https://example.org/y"}"#);
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tabs.active().url, "https://example.org/y");
        for bad in ["javascript:alert(1)", "file:///etc/hosts", "http://app.localhost/settings", ""] {
            app.on_android(&json!({"ev": "open", "url": bad}).to_string());
        }
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tabs.active().url, "https://example.org/y");
    }

    #[test]
    fn a_web_page_cannot_pretend_to_be_the_phone() {
        let (mut app, log) = app();
        app.say(WEB, r#"{"ev":"open","url":"https://evil.example/"}"#);
        app.say(WEB, r#"{"cmd":"siteResetAll"}"#);
        app.say(WEB, r#"{"cmd":"openDownloads"}"#);
        assert!(log.loads.borrow().is_empty());
        assert!(log.asks.borrow().is_empty());
    }

    #[test]
    fn open_file_names_the_download_android_knows() {
        let (mut app, log) = app();
        app.on_android(r#"{"ev":"download","name":"a.pdf","id":41}"#);
        let d = app.state.downloads[0].clone();
        let cmd = json!({ "cmd": "downloadOpen", "name": d.name, "folder": d.folder, "time": d.time }).to_string();
        app.say("http://app.localhost/downloads", &cmd);
        assert!(!asked(&log).iter().any(|a| a["do"] == "downloadOpen")); // not finished yet
        app.on_android(r#"{"ev":"downloadDone","name":"a.pdf","ok":true}"#);
        app.say("http://app.localhost/downloads", &cmd);
        assert_eq!(last(&log)["do"], "downloadOpen");
        assert_eq!(last(&log)["id"], 41);
    }

    #[test]
    fn downloads_are_listed() {
        let (mut app, _log) = app();
        app.on_android(r#"{"ev":"download","name":"a.pdf"}"#);
        assert_eq!(app.state.downloads[0].status, "downloading");
        app.on_android(r#"{"ev":"downloadDone","name":"other","ok":true}"#);
        assert_eq!(app.state.downloads[0].status, "downloading");
        app.on_android(r#"{"ev":"downloadDone","name":"a.pdf","ok":false}"#);
        assert_eq!(app.state.downloads[0].status, "failed");
        app.on_bar("newPrivateTab", &json!({}));
        app.on_android(r#"{"ev":"download","name":"secret.pdf"}"#);
        assert_eq!(app.state.downloads.len(), 1);
    }

    #[test]
    fn a_site_asks_and_the_answer_is_kept() {
        let (mut app, log) = app();
        on_web(&mut app, "https://www.example.com/call");
        perm(&mut app, 7, "https://www.example.com", &["camera", "microphone"]);
        let q = last(&log);
        assert_eq!(q["do"], "permAsk");
        assert_eq!(q["text"], "example.com wants to use your camera and use your microphone.");
        // a second question while one is open is refused
        perm(&mut app, 8, "https://www.example.com", &["location"]);
        assert_eq!(last(&log), json!({"do": "permResult", "id": 8, "allow": false}));
        app.on_android(r#"{"ev":"permAnswer","id":7,"allow":true,"remember":true}"#);
        assert_eq!(last(&log), json!({"do": "permResult", "id": 7, "allow": true}));
        assert_eq!(app.state.settings.site_perms["example.com"], [0, 1, 1]);
        perm(&mut app, 9, "https://www.example.com", &["camera"]);
        assert_eq!(last(&log), json!({"do": "permResult", "id": 9, "allow": true}));
    }

    #[test]
    fn a_site_is_refused() {
        let (mut app, log) = app();
        on_web(&mut app, "http://plain.example/");
        perm(&mut app, 1, "http://plain.example", &["location"]);
        assert_eq!(last(&log)["allow"], false);
        on_web(&mut app, "https://example.com/");
        app.state.settings.perm_location = "block".into();
        perm(&mut app, 2, "https://example.com", &["location"]);
        assert_eq!(last(&log)["allow"], false);
        app.state.settings.perm_location = "ask".into();
        perm(&mut app, 3, "https://example.com", &["location"]);
        assert_eq!(last(&log)["do"], "permAsk");
        app.on_android(r#"{"ev":"permAnswer","id":3}"#); // dismissed
        assert_eq!(last(&log)["allow"], false);
        assert!(app.state.settings.site_perms.is_empty());
        // an answer nobody asked for does nothing
        let n = log.asks.borrow().len();
        app.on_android(r#"{"ev":"permAnswer","id":3,"allow":true,"remember":true}"#);
        assert_eq!(log.asks.borrow().len(), n);
    }

    #[test]
    fn the_site_settings_buttons_and_cookies() {
        let (mut app, log) = app();
        app.start_phone();
        assert_eq!(asked(&log)[0], json!({"do": "ready"}));
        assert_eq!(last(&log), json!({"do": "cookies", "allow": false}));
        app.say(
            "http://app.localhost/settings",
            r#"{"cmd":"sitePerm","site":"a.example","perm":"camera","value":"block"}"#,
        );
        assert_eq!(app.state.settings.site_perms["a.example"], [0, 2, 0]);
        app.say(
            "http://app.localhost/settings",
            r#"{"cmd":"sitePerm","site":"a.example","perm":"camera","value":"ask"}"#,
        );
        assert!(app.state.settings.site_perms.is_empty());
        app.say("http://app.localhost/settings", r#"{"cmd":"setSetting","key":"cookies_3p","value":"incognito"}"#);
        let cookies = asked(&log).into_iter().filter(|a| a["do"] == "cookies").next_back();
        assert_eq!(cookies, Some(json!({"do": "cookies", "allow": true})));
        app.on_bar("newPrivateTab", &json!({}));
        assert!(asked(&log).contains(&json!({"do": "cookies", "allow": false})));
        let _ = bar("barInit", "");
    }
}
