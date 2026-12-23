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
                return self.sign_in(p);
            }
            "signInCancel" => {
                self.sign_in_seq += 1; // whatever still arrives for the old one is dropped
                return;
            }
            "disconnect" => {
                if let Some(p) = self.provider() {
                    oauth::forget(p);
                }
                self.sign_in_seq += 1;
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

    fn sign_in(&mut self, p: Provider) {
        self.sign_in_seq += 1;
        let seq = self.sign_in_seq;
        self.toast("Finish signing in in your browser");
        self.host.spawn(Box::new(move |report: &dyn Fn(Done)| {
            let show = |url: String| -> Result<(), String> {
                report(Done::SignInPage { seq, url });
                Ok(())
            };
            report(match oauth::sign_in(p, show) {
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
            Done::SignInPage { seq, url } => {
                if seq == self.sign_in_seq && url.starts_with("https://login.microsoftonline.com/") {
                    self.phone(json!({"do": "openSignIn", "url": url}));
                }
                return;
            }
            Done::SignedIn { seq, account, refresh } => {
                if seq != self.sign_in_seq {
                    return;
                }
                if let Err(e) = oauth::store_refresh(Provider::OneDrive, &refresh) {
                    self.error_box(&e);
                    return;
                }
                self.state.backup.provider = Some(Provider::OneDrive.name().to_string());
                self.state.backup.account = Some(account);
                self.state.save();
                self.push_state();
                self.to_page(r#"{"type":"signedIn"}"#);
                return;
            }
            Done::SignInFailed { seq, error } => {
                if seq == self.sign_in_seq {
                    self.error_box(&error);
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
        page(&mut app, json!({"cmd": "connect", "provider": "OneDrive"}));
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
