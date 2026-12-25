//! OneDrive backup on the phone. Signing in (`oauth.rs`) and the files in OneDrive (`cloud.rs`) are the same as on the
//! computers; here the work runs on a thread of its own and its result comes back as a `Done`.

use super::{web, App, Host};
use crate::cloud::{self, BackupMeta, Payload};
use crate::oauth::{self, Provider};
use crate::rules;
use crate::state::{self, Settings};
use serde_json::{json, Value};

/// What a job tells the browser.
pub enum Done {
    /// The search engine's suggestions for what was in the address bar (`seq` says after which keystroke).
    Suggest {
        seq: u32,
        typed: String,
        list: Vec<String>,
    },
    /// A batch of a page's text, translated.
    Translated {
        run: u32,
        id: u32,
        out: Vec<String>,
    },
    TranslateFailed {
        run: u32,
        error: String,
    },
    /// The sign-in page to show (`seq` says which press of the button it belongs to).
    SignInPage {
        seq: u32,
        url: String,
    },
    SignedIn {
        seq: u32,
        account: String,
        refresh: String,
    },
    SignInFailed {
        seq: u32,
        error: String,
    },
    BackedUp,
    Backups(Vec<BackupMeta>),
    Restored(Box<Payload>),
    Deleted,
    Failed(String),
    /// A check or a download of a newer version of the app (`update.rs`).
    Update(crate::update::Msg),
}

/// A sign-in that is shown in the app's own page.
#[derive(Clone)]
pub(super) struct InPage {
    /// The tab it is shown in.
    pub(super) tab: u32,
    /// The page Connect was pressed on; the sign-in ends there.
    back: String,
    /// Connect was pressed on the way to restoring a backup, so that goes on afterwards.
    restore: bool,
}

/// Work that waits for the network. It is given the way to report back.
pub type Job = Box<dyn FnOnce(&dyn Fn(Done)) + Send>;

/// Tabs opened from a backup, at most.
const MAX_RESTORED_TABS: usize = 10;

/// A job with one result.
fn job(work: impl FnOnce() -> Result<Done, String> + Send + 'static) -> Job {
    Box::new(move |report: &dyn Fn(Done)| report(work().unwrap_or_else(Done::Failed)))
}

/// Settings from a backup. What only means something on the device it was made on stays as it is here.
fn restored_settings(mut theirs: Settings, ours: &Settings, from_a_phone: bool) -> Settings {
    theirs.download_dir = ours.download_dir.clone();
    // a computer's backup knows nothing about the phone's own settings
    if !from_a_phone {
        theirs.site_perms = ours.site_perms.clone();
        theirs.perm_location = ours.perm_location.clone();
        theirs.perm_camera = ours.perm_camera.clone();
        theirs.perm_microphone = ours.perm_microphone.clone();
        theirs.cookies_3p = ours.cookies_3p.clone();
        theirs.desktop_default = ours.desktop_default;
    }
    theirs.migrate();
    theirs
}

impl<H: Host> App<H> {
    fn provider(&self) -> Option<Provider> {
        self.state.backup.provider.as_deref().and_then(Provider::parse)
    }

    fn make_payload(&self) -> Payload {
        let it = &self.state.backup.items;
        let contents =
            [(it.bookmarks, "Bookmarks"), (it.history, "History"), (it.tabs, "Tabs"), (it.settings, "Settings")]
                .iter()
                .filter(|x| x.0)
                .map(|x| x.1.to_string())
                .collect();
        Payload {
            version: 1,
            device_id: self.state.device_id.clone(),
            device_name: self.state.device_name.clone(),
            os: "Android".to_string(),
            created: state::now_iso(),
            contents,
            bookmarks: it.bookmarks.then(|| self.state.bookmarks.clone()),
            history: it.history.then(|| self.state.history.clone()),
            tabs: it.tabs.then(|| {
                self.tabs.list().iter().filter(|t| !t.private && web(&t.url)).map(|t| t.url.clone()).collect()
            }),
            settings: it.settings.then(|| self.state.settings.clone()),
        }
    }

    /// The buttons of Settings, Backup and Sync.
    pub(super) fn backup_command(&mut self, cmd: &str, v: &Value) {
        let flag = v["value"].as_bool().unwrap_or(false);
        match cmd {
            "setItem" => {
                let it = &mut self.state.backup.items;
                match v["key"].as_str().unwrap_or("") {
                    "bookmarks" => it.bookmarks = flag,
                    "history" => it.history = flag,
                    "tabs" => it.tabs = flag,
                    "settings" => it.settings = flag,
                    _ => {}
                }
            }
            "setFrequency" => self.state.backup.frequency = v["value"].as_str().unwrap_or("").to_string(),
            "setWifi" => self.state.backup.wifi_only = flag,
            "connect" => {
                let Some(p) = v["provider"].as_str().and_then(Provider::parse) else { return };
                // In the app's own page, unless the person asked for the phone's web browser.
                let in_page = (v["external"].as_bool() != Some(true)).then(|| InPage {
                    tab: self.tabs.active_id(),
                    // `internal` only ever makes an address of the browser's own pages
                    back: rules::internal(v["back"].as_str().unwrap_or("settings#backup")),
                    restore: v["restore"].as_bool() == Some(true),
                });
                return self.sign_in(p, in_page);
            }
            "signInCancel" => {
                self.drop_sign_in();
                return;
            }
            "disconnect" => {
                if let Some(p) = self.provider() {
                    oauth::forget(p);
                }
                self.drop_sign_in();
                self.state.backup.provider = None;
                self.state.backup.account = None;
                self.toast("Disconnected. Your backups stay in the account.");
            }
            "backupNow" => {
                let Some(p) = self.provider() else { return self.toast("Connect an account first.") };
                let payload = self.make_payload();
                self.toast("Backing up...");
                return self.host.spawn(job(move || cloud::upload(p, &payload).map(|_| Done::BackedUp)));
            }
            "listBackups" => {
                if let Some(p) = self.provider() {
                    self.host.spawn(job(move || cloud::list(p).map(Done::Backups)));
                }
                return;
            }
            "restore" => {
                if let Some(p) = self.provider() {
                    let id = v["backupId"].as_str().unwrap_or("").to_string();
                    // an id of OneDrive: letters, digits and a few signs, never a path
                    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "!-_.".contains(c)) {
                        self.host.spawn(job(move || cloud::download(p, &id).map(|x| Done::Restored(Box::new(x)))));
                    }
                }
                return;
            }
            "deleteBackup" => {
                if let Some(p) = self.provider() {
                    let device = self.state.device_id.clone();
                    self.host.spawn(job(move || cloud::delete_device(p, &device).map(|_| Done::Deleted)));
                }
                return;
            }
            _ => return,
        }
        self.state.save();
        self.push_state();
    }

    /// Whatever still arrives for a sign-in that was under way is ignored.
    pub(super) fn drop_sign_in(&mut self) {
        self.sign_in_seq += 1;
        self.sign_in_page = None;
    }

    /// Is the sign-in shown in the app still what the person is looking at?
    fn at_sign_in(&self, s: &InPage) -> bool {
        self.tabs.active_id() == s.tab && !rules::is_internal(&self.shown)
    }

    /// Goes back from the sign-in page to where Connect was pressed, and tells that page how it went.
    fn leave_sign_in(&mut self, back: &str, msg: Value) {
        self.after_load = Some(msg.to_string());
        let id = self.tabs.active_id();
        self.tabs.set_url(id, back);
        self.begin_load(back);
    }

    fn sign_in(&mut self, p: Provider, in_page: Option<InPage>) {
        self.drop_sign_in();
        let seq = self.sign_in_seq;
        // A code from a text message or another app can take longer to fetch when the page is in the app.
        let (ending, wait) = if in_page.is_some() {
            ("<p>Going back to RM Browser\u{2026}</p>".to_string(), 600)
        } else {
            self.toast("Finish signing in in your browser");
            let close = "<p>You can close this tab and return to RM Browser.</p>";
            (format!("{close}{}", crate::token_store::AFTER_SIGN_IN), 180)
        };
        self.sign_in_page = in_page;
        self.host.spawn(Box::new(move |report: &dyn Fn(Done)| {
            let show = |url: String| -> Result<(), String> {
                report(Done::SignInPage { seq, url });
                Ok(())
            };
            report(match oauth::sign_in_ending(p, &ending, std::time::Duration::from_secs(wait), show) {
                Ok(login) => match login.tokens.refresh_token {
                    Some(refresh) => Done::SignedIn { seq, account: login.account, refresh },
                    None => Done::SignInFailed { seq, error: "The account did not allow offline access".into() },
                },
                Err(error) => Done::SignInFailed { seq, error },
            });
        }));
    }

    fn error_box(&self, msg: &str) {
        self.to_page(&json!({"type": "error", "msg": msg}).to_string());
    }

    /// A job has something to say.
    pub fn on_done(&mut self, done: Done) {
        match done {
            Done::Suggest { seq, typed, list } => {
                self.on_suggest(seq, &typed, &list);
                return;
            }
            Done::Translated { run, id, out } => {
                self.on_translated(run, id, &out);
                return;
            }
            Done::TranslateFailed { run, error } => {
                self.on_translate_failed(run, &error);
                return;
            }
            Done::SignInPage { seq, url } => {
                if seq == self.sign_in_seq && url.starts_with("https://login.microsoftonline.com/") {
                    match self.sign_in_page.clone() {
                        None => self.phone(json!({"do": "openSignIn", "url": url})),
                        // still on the page where Connect was pressed: show Microsoft's page there
                        Some(s)
                            if self.tabs.active_id() == s.tab && rules::route(&self.shown) == rules::route(&s.back) =>
                        {
                            self.phone(json!({"do": "signInStarted"}));
                            self.tabs.set_url(s.tab, &url);
                            self.begin_load(&url);
                        }
                        Some(_) => self.drop_sign_in(), // the person has gone elsewhere already
                    }
                }
                return;
            }
            Done::SignedIn { seq, account, refresh } => {
                if seq != self.sign_in_seq {
                    return;
                }
                let in_page = self.sign_in_page.take();
                if let Err(e) = oauth::store_refresh(Provider::OneDrive, &refresh) {
                    match in_page {
                        Some(s) if self.at_sign_in(&s) => {
                            self.leave_sign_in(&s.back, json!({"type": "signInFailed", "msg": e}))
                        }
                        Some(s) => {
                            self.tabs.set_url(s.tab, &s.back);
                            self.error_box(&e);
                        }
                        None => self.error_box(&e),
                    }
                    return;
                }
                self.state.backup.provider = Some(Provider::OneDrive.name().to_string());
                self.state.backup.account = Some(account);
                self.state.save();
                match in_page {
                    Some(s) if self.at_sign_in(&s) => {
                        self.leave_sign_in(&s.back, json!({"type": "signedIn", "restore": s.restore, "back": true}))
                    }
                    // another tab is in front: the sign-in's tab shows Backup again when it is next opened
                    Some(s) => {
                        self.tabs.set_url(s.tab, &s.back);
                        self.push_bar();
                        self.persist();
                        self.toast("Connected to OneDrive");
                    }
                    None => {
                        self.push_state();
                        self.to_page(r#"{"type":"signedIn"}"#);
                    }
                }
                return;
            }
            Done::SignInFailed { seq, error } => {
                if seq == self.sign_in_seq {
                    match self.sign_in_page.take() {
                        Some(s) if self.at_sign_in(&s) => {
                            self.leave_sign_in(&s.back, json!({"type": "signInFailed", "msg": error}))
                        }
                        Some(s) => {
                            self.tabs.set_url(s.tab, &s.back);
                            self.persist();
                            self.toast("The OneDrive sign-in did not work. Press Connect to try again.");
                        }
                        None => self.error_box(&error),
                    }
                }
                return;
            }
            Done::BackedUp => {
                self.state.backup.last_backup = Some(state::now_human());
                self.toast("Backup finished");
            }
            Done::Backups(list) => {
                self.to_page(&json!({"type": "backups", "list": list}).to_string());
                return;
            }
            Done::Restored(payload) => return self.restore(*payload),
            Done::Deleted => {
                self.state.backup.last_backup = None;
                self.toast("This device's backup was deleted");
            }
            Done::Failed(error) => return self.error_box(&error),
            Done::Update(msg) => return self.on_update(msg),
        }
        self.state.save();
        self.refresh_page();
    }

    /// Bookmarks and history are merged by address, the settings are replaced, up to ten tabs are opened.
    fn restore(&mut self, payload: Payload) {
        let mut added = 0;
        for b in payload.bookmarks.unwrap_or_default() {
            if !self.state.bookmarks.iter().any(|x| x.url == b.url) {
                self.state.bookmarks.push(b);
                added += 1;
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
            self.state.settings = restored_settings(s, &self.state.settings, payload.os == "Android");
        }
        if let Some(urls) = payload.tabs {
            let here = self.tabs.active_id();
            for u in urls.iter().filter(|u| web(u) && rules::loadable(u)).take(MAX_RESTORED_TABS) {
                if !self.tabs.list().iter().any(|t| !t.private && t.url == *u) {
                    self.tabs.open(u);
                }
            }
            self.tabs.activate(here); // the person stays where they are
        }
        self.state.save();
        self.persist();
        self.sync_cookies();
        self.push_bar();
        self.push_state();
        self.to_page(&json!({"type": "restored", "from": payload.device_name, "added": added}).to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, Log};
    use super::*;
    use crate::state::Bookmark;

    const PAGE: &str = "http://app.localhost/settings";

    fn page(app: &mut App<Log>, body: Value) {
        app.on_ipc(PAGE, &body.to_string());
    }

    fn connected() -> (App<Log>, Log) {
        let (mut app, log) = app();
        app.state.backup.provider = Some("OneDrive".into());
        app.state.backup.account = Some("me@example.com".into());
        (app, log)
    }

    fn evals(log: &Log) -> String {
        log.evals.borrow().join("\n")
    }

    #[test]
    fn network_work_runs_on_its_own_and_only_when_connected() {
        let (mut app, log) = app();
        for c in ["backupNow", "listBackups", "deleteBackup"] {
            page(&mut app, json!({"cmd": c}));
        }
        page(&mut app, json!({"cmd": "restore", "backupId": "A1!2"}));
        assert_eq!(log.jobs.borrow().len(), 0);
        page(&mut app, json!({"cmd": "connect", "provider": "Google Drive"}));
        assert_eq!(log.jobs.borrow().len(), 0);
        page(&mut app, json!({"cmd": "connect", "provider": "OneDrive"}));
        assert_eq!(log.jobs.borrow().len(), 1);
        let (mut app, log) = connected();
        page(&mut app, json!({"cmd": "backupNow"}));
        page(&mut app, json!({"cmd": "restore", "backupId": "../../me"}));
        assert_eq!(log.jobs.borrow().len(), 1);
    }

    #[test]
    fn only_microsoft_is_opened_and_a_cancelled_sign_in_is_dropped() {
        let (mut app, log) = app();
        page(&mut app, json!({"cmd": "connect", "provider": "OneDrive", "external": true}));
        let seq = app.sign_in_seq;
        app.on_done(Done::SignInPage { seq, url: "https://evil.example/".into() });
        assert!(log.asks.borrow().is_empty());
        let url = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?x=1";
        app.on_done(Done::SignInPage { seq, url: url.into() });
        assert!(log.asks.borrow().last().unwrap().contains("openSignIn"));
        page(&mut app, json!({"cmd": "signInCancel"}));
        app.on_done(Done::SignedIn { seq, account: "late".into(), refresh: "t".into() });
        assert_eq!(app.state.backup.provider, None);
    }

    const MS: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?x=1";
    const BACKUP: &str = "http://app.localhost/settings#backup";

    fn loaded(app: &mut App<Log>, url: &str) {
        app.on_page_load(true, url);
        app.on_page_load(false, url);
    }

    /// Connect pressed on the Backup page, and Microsoft's page shown in its place.
    fn signing_in(restore: bool) -> (App<Log>, Log, u32) {
        let (mut app, log) = app();
        app.navigate(BACKUP);
        loaded(&mut app, BACKUP);
        page(
            &mut app,
            json!({"cmd": "connect", "provider": "OneDrive", "back": "settings#backup", "restore": restore}),
        );
        let seq = app.sign_in_seq;
        app.on_done(Done::SignInPage { seq, url: MS.into() });
        assert_eq!(log.loads.borrow().last().unwrap(), MS);
        loaded(&mut app, MS);
        (app, log, seq)
    }

    #[test]
    fn the_sign_in_page_opens_in_the_app_and_comes_back_to_backup() {
        let (mut app, log, seq) = signing_in(true);
        assert!(log.asks.borrow().iter().any(|a| a.contains("signInStarted")));
        assert!(!log.asks.borrow().iter().any(|a| a.contains("openSignIn")));
        assert!(app.state.history.iter().all(|h| !h.url.contains("microsoftonline")));
        loaded(&mut app, "http://localhost:5000/?code=abc&state=x");
        assert!(app.state.history.iter().all(|h| !h.url.contains("code=")));
        // the store for the sign-in needs Android's key, which the tests do not have: either way the app goes back
        app.on_done(Done::SignedIn { seq, account: "me@example.com".into(), refresh: "t".into() });
        assert_eq!(log.loads.borrow().last().unwrap(), BACKUP);
        assert!(app.sign_in_page.is_none());
        loaded(&mut app, BACKUP);
        log.evals.borrow_mut().clear();
        page(&mut app, json!({"cmd": "getState"}));
        assert!(evals(&log).contains("signedIn") || evals(&log).contains("signInFailed"), "{}", evals(&log));
        log.evals.borrow_mut().clear();
        page(&mut app, json!({"cmd": "getState"}));
        assert!(!evals(&log).contains("signedIn") && !evals(&log).contains("signInFailed"));
    }

    #[test]
    fn a_failed_sign_in_is_told_on_the_backup_page() {
        let (mut app, log, seq) = signing_in(false);
        app.on_done(Done::SignInFailed { seq, error: "server_error".into() });
        assert_eq!(log.loads.borrow().last().unwrap(), BACKUP);
        loaded(&mut app, BACKUP);
        log.evals.borrow_mut().clear();
        page(&mut app, json!({"cmd": "getState"}));
        assert!(evals(&log).contains("signInFailed") && evals(&log).contains("server_error"));
    }

    #[test]
    fn leaving_the_sign_in_page_ends_it() {
        // the back button: one of the browser's own pages starts to load in that tab
        let (mut app, _log, seq) = signing_in(false);
        app.on_page_load(true, BACKUP);
        assert!(app.sign_in_page.is_none());
        app.on_done(Done::SignedIn { seq, account: "late".into(), refresh: "t".into() });
        assert_eq!(app.state.backup.provider, None);
        // another address typed in the address bar
        let (mut app, _log, seq) = signing_in(false);
        app.navigate("https://example.com/");
        app.on_done(Done::SignedIn { seq, account: "late".into(), refresh: "t".into() });
        assert_eq!(app.state.backup.provider, None);
    }

    #[test]
    fn a_sign_in_page_is_not_pushed_on_someone_who_has_moved_on() {
        let (mut app, log) = app();
        app.navigate(BACKUP);
        loaded(&mut app, BACKUP);
        page(&mut app, json!({"cmd": "connect", "provider": "OneDrive"}));
        let seq = app.sign_in_seq;
        app.navigate("https://example.com/");
        app.on_done(Done::SignInPage { seq, url: MS.into() });
        assert_eq!(log.loads.borrow().last().unwrap(), "https://example.com/");
    }

    #[test]
    fn a_result_for_another_tab_does_not_take_over_the_one_in_front() {
        let (mut app, log, seq) = signing_in(false);
        app.on_bar("newTab", &json!({}));
        let loads = log.loads.borrow().len();
        app.on_done(Done::SignInFailed { seq, error: "server_error".into() });
        assert_eq!(log.loads.borrow().len(), loads);
        // and that tab does not go on showing Microsoft's page
        assert!(app.sign_in_page.is_none());
        app.on_bar("closeTab", &json!({"id": app.tabs.active_id()}));
        assert_eq!(log.loads.borrow().last().unwrap(), BACKUP);
    }

    #[test]
    fn the_backup_leaves_private_tabs_and_passwords_out() {
        let (mut app, _log) = app();
        app.on_android(r#"{"ev":"open","url":"https://example.com/kept"}"#);
        app.on_bar("newPrivateTab", &json!({}));
        app.navigate("https://secret.example/");
        app.state.backup.items.history = true;
        let p = app.make_payload();
        assert_eq!(p.tabs.as_deref(), Some(&["https://example.com/kept".to_string()][..]));
        let text = serde_json::to_string(&p).unwrap();
        assert!(!text.contains("secret.example"), "{text}");
        assert!(!text.contains("password\":"), "{text}");
        assert_eq!(p.os, "Android");
    }

    #[test]
    fn restoring_merges_and_keeps_what_belongs_to_this_phone() {
        let (mut app, log) = connected();
        app.state.settings.site_perms.insert("a.example".into(), [1, 0, 0]);
        app.state.bookmarks.push(Bookmark { title: "Here".into(), url: "https://here.example/".into() });
        let mut theirs = Settings::default();
        theirs.theme = "Dark".into();
        let mut p = app.make_payload();
        p.os = "Windows".into();
        p.device_name = "Desk".into();
        p.settings = Some(theirs);
        p.bookmarks = Some(vec![
            Bookmark { title: "Here".into(), url: "https://here.example/".into() },
            Bookmark { title: "There".into(), url: "https://there.example/".into() },
        ]);
        p.tabs = Some(vec!["https://tab.example/".into(), "javascript:alert(1)".into()]);
        let before = app.tabs.active_id();
        app.on_done(Done::Restored(Box::new(p)));
        assert_eq!(app.state.bookmarks.len(), 2);
        assert_eq!(app.state.settings.theme, "Dark");
        assert_eq!(app.state.settings.site_perms["a.example"], [1, 0, 0]);
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tabs.active_id(), before);
        assert!(evals(&log).contains("\"type\":\"restored\""));
    }
}
