//! Updating the phone app. Looking for a newer build and downloading it (`update.rs`) is the same as on the computers.
//! Installing is done by Android's own installer (`Updater.java`), which always asks the person first: an ordinary app
//! cannot replace itself silently. So "automatic" means: look about every 6 hours when the app is opened, download a
//! newer build on a connection that costs nothing. It is then installed when the app is left, if Android allows that
//! without asking (Android 12 and later), or when the person taps Install.

use super::{backup::Done, App, Host};
use crate::state;
use crate::update::{self, Found, Msg, Status};
use serde_json::{json, Value};
use std::path::PathBuf;

const EVERY_SECS: u64 = 6 * 60 * 60;

const TEST_KEY: &str =
    "The newest build was signed with GitHub's throw-away test key, which changes with every build, \
so Android will not accept it as an update. Set up your own signing key once (see the README); after that, builds can \
be installed over each other. Until then, remove this app and install the new file by hand. Removing the app deletes \
its data, so back up to OneDrive first.";

/// Where the update stands.
pub struct Upd {
    status: Status,
    found: Option<Found>,
    /// The downloaded file, ready for the installer.
    file: Option<PathBuf>,
    busy: bool,
    /// The app has looked at least once since it was started.
    looked: bool,
}

impl Upd {
    pub fn new() -> Upd {
        let status = if update::repo().is_some() { Status::Idle } else { Status::Off };
        Upd { status, found: None, file: None, busy: false, looked: false }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl<H: Host> App<H> {
    /// For the About page: the same shape the computer versions send.
    pub(super) fn update_json(&self) -> String {
        json!({
            "version": option_env!("RM_VERSION").unwrap_or(update::VERSION),
            "build": update::build(),
            "arch": update::arch_label(),
            "enabled": update::repo().is_some(),
            "self": false,
            "info": self.upd.status,
        })
        .to_string()
    }

    /// The app was started or brought back: looks for a newer build when it is time.
    pub(super) fn resumed(&mut self) {
        let first = !std::mem::replace(&mut self.upd.looked, true);
        if !self.state.updates.auto || update::repo().is_none() {
            return;
        }
        // found on mobile data: the connection may be a free one by now
        if matches!(self.upd.status, Status::Available { .. }) {
            self.phone(json!({"do": "netAsk"}));
            return;
        }
        if !matches!(self.upd.status, Status::Idle | Status::UpToDate | Status::Error { .. }) {
            return;
        }
        let (last, now) = (self.state.updates.checked_at, now_secs());
        // a file downloaded before the app was closed: look again at once, so it can be offered
        let waiting = first && update::pending();
        if waiting || now < last || now - last >= EVERY_SECS {
            self.check_update(false);
        }
    }

    fn check_update(&mut self, user: bool) {
        if update::repo().is_none() {
            self.upd.status = Status::Off;
            self.push_state();
            return;
        }
        if self.upd.busy {
            return;
        }
        self.upd.busy = true;
        if user {
            self.upd.status = Status::Checking;
            self.push_state();
        }
        self.host.spawn(Box::new(move |report: &dyn Fn(Done)| {
            report(Done::Update(Msg::Checked { result: update::check(), user }))
        }));
    }

    fn download_update(&mut self) {
        let Some(found) = self.upd.found.clone() else { return };
        if self.upd.busy {
            return;
        }
        self.upd.busy = true;
        self.upd.status = Status::Downloading { version: found.version.clone(), percent: 0 };
        self.host.spawn(Box::new(move |report: &dyn Fn(Done)| {
            let result = update::download(&found, |p| report(Done::Update(Msg::Progress(p))));
            report(Done::Update(Msg::Downloaded(result)))
        }));
        self.push_state();
    }

    /// The buttons of the About page.
    pub(super) fn update_command(&mut self, cmd: &str, v: &Value) {
        match cmd {
            "checkUpdate" => self.check_update(true),
            "downloadUpdate" => self.download_update(),
            "installUpdate" => {
                if !matches!(self.upd.status, Status::Ready { .. }) {
                    return;
                }
                match self.upd.file.as_ref().filter(|f| f.is_file()) {
                    Some(f) => {
                        let path = f.display().to_string();
                        self.phone(json!({"do": "install", "path": path}));
                    }
                    None => {
                        self.upd.status = Status::Idle;
                        self.push_state();
                    }
                }
            }
            "setUpdateAuto" => {
                self.state.updates.auto = v["value"].as_bool().unwrap_or(false);
                self.state.save();
                self.push_state();
                if self.state.updates.auto {
                    self.resumed();
                }
            }
            _ => {}
        }
    }

    /// A check or a download has something to say.
    pub(super) fn on_update(&mut self, msg: Msg) {
        match msg {
            Msg::Checked { result, user } => {
                self.upd.busy = false;
                match result {
                    Ok(found) => {
                        self.state.updates.last_check = Some(state::now_human());
                        self.state.updates.checked_at = now_secs();
                        self.state.save();
                        self.upd.file = None;
                        match found {
                            None => {
                                update::clean();
                                self.upd.found = None;
                                self.upd.status = Status::UpToDate;
                            }
                            Some(f) if f.test_key => {
                                self.upd.found = None;
                                self.upd.status = Status::Blocked { version: f.version, message: TEST_KEY.to_string() };
                            }
                            Some(f) => {
                                let have = update::kept(&f);
                                self.upd.status = Status::Available { version: f.version.clone(), manual: false };
                                self.upd.found = Some(f);
                                if have {
                                    // downloaded before: nothing is fetched again
                                    return self.download_update();
                                }
                                if self.state.updates.auto {
                                    // the phone answers "netFree" when the connection costs nothing
                                    self.phone(json!({"do": "netAsk"}));
                                }
                            }
                        }
                    }
                    // a look nobody asked for fails quietly
                    Err(message) if user => self.upd.status = Status::Error { message },
                    Err(_) => {
                        if matches!(self.upd.status, Status::Checking) {
                            self.upd.status = Status::Idle;
                        }
                    }
                }
            }
            Msg::Progress(p) => {
                if let Status::Downloading { percent, .. } = &mut self.upd.status {
                    *percent = p;
                }
            }
            Msg::Downloaded(result) => {
                self.upd.busy = false;
                match result {
                    Ok(path) => {
                        let version = self.upd.found.as_ref().map(|f| f.version.clone()).unwrap_or_default();
                        self.upd.status = Status::Ready { version: version.clone() };
                        let (text, auto) = (path.display().to_string(), self.state.updates.auto);
                        self.phone(json!({"do": "updateReady", "path": text, "version": version, "auto": auto}));
                        self.upd.file = Some(path);
                    }
                    Err(message) => self.upd.status = Status::Error { message },
                }
            }
        }
        self.push_state();
    }

    /// The app has left the screen: the moment to install without getting in the way. Android decides whether that is
    /// allowed without asking (`Updater.java`); when it is not, nothing happens and the Install button stays.
    pub(super) fn hidden(&mut self) {
        if !self.state.updates.auto || !matches!(self.upd.status, Status::Ready { .. }) {
            return;
        }
        // the app is closed by an update: a private tab would be gone
        if self.tabs.list().iter().any(|t| t.private) {
            return;
        }
        if let Some(f) = self.upd.file.as_ref().filter(|f| f.is_file()) {
            let path = f.display().to_string();
            self.phone(json!({"do": "installQuiet", "path": path}));
        }
    }

    /// The connection costs nothing (the answer to "netAsk").
    pub(super) fn net_free(&mut self) {
        if self.state.updates.auto && matches!(self.upd.status, Status::Available { .. }) {
            self.download_update();
        }
    }

    /// Android would refuse the downloaded file (`Updater.java` says why).
    pub(super) fn install_blocked(&mut self, message: &str) {
        if !matches!(self.upd.status, Status::Ready { .. }) {
            return;
        }
        let version = self.upd.found.take().map(|f| f.version).unwrap_or_default();
        self.upd.file = None;
        update::clean();
        self.upd.status = Status::Blocked { version, message: message.to_string() };
        self.push_state();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, bar, Log};
    use super::*;

    const ABOUT: &str = "http://app.localhost/settings";
    const PAGE_OF_APP: &str = "http://app.localhost/newtab";

    fn found(test_key: bool) -> Found {
        Found {
            version: "9.0.0".into(),
            build: 99,
            name: "rm-test.apk".into(),
            url: "https://github.com/o/r/releases/download/latest/rm-test.apk".into(),
            sha256: "00".into(),
            size: 1,
            test_key,
        }
    }

    fn checked(result: Result<Option<Found>, String>, user: bool) -> Done {
        Done::Update(Msg::Checked { result, user })
    }

    fn status(app: &App<Log>) -> Value {
        serde_json::from_str::<Value>(&app.update_json()).unwrap()["info"].clone()
    }

    fn asked(log: &Log, what: &str) -> bool {
        log.asks.borrow().iter().any(|a| a.contains(&format!("\"do\":\"{what}\"")))
    }

    #[test]
    fn a_newer_build_is_fetched_only_on_a_free_connection_and_installed_only_when_asked() {
        let (mut app, log) = app();
        app.on_done(checked(Ok(Some(found(false))), false));
        assert_eq!(status(&app)["status"], "available");
        assert!(asked(&log, "netAsk"));
        assert!(log.jobs.borrow().is_empty()); // nothing is downloaded before the phone has answered
        app.on_android(r#"{"ev":"netFree"}"#);
        assert_eq!((status(&app)["status"].as_str(), log.jobs.borrow().len()), (Some("downloading"), 1));
        app.on_done(Done::Update(Msg::Progress(40)));
        assert_eq!(status(&app)["percent"], 40);

        let file = std::env::temp_dir().join(format!("rm-upd-{}.apk", std::process::id()));
        std::fs::write(&file, b"apk").unwrap();
        app.on_done(Done::Update(Msg::Downloaded(Ok(file.clone()))));
        assert_eq!(status(&app)["status"], "ready");
        assert!(asked(&log, "updateReady"));
        assert!(!asked(&log, "install") && !asked(&log, "installQuiet")); // not while the app is on screen
        app.on_ipc(ABOUT, r#"{"cmd":"installUpdate"}"#);
        assert!(asked(&log, "install"));

        // leaving the app installs by itself, but not with the switch off or a private tab open
        app.on_ipc(ABOUT, r#"{"cmd":"setUpdateAuto","value":false}"#);
        app.on_android(r#"{"ev":"hidden"}"#);
        assert!(!asked(&log, "installQuiet"));
        app.on_ipc(ABOUT, r#"{"cmd":"setUpdateAuto","value":true}"#);
        let normal = app.tabs.active_id();
        app.on_ipc(PAGE_OF_APP, &bar("newPrivateTab", ""));
        app.on_android(r#"{"ev":"hidden"}"#);
        assert!(!asked(&log, "installQuiet"));
        let private = app.tabs.active_id();
        app.on_ipc(PAGE_OF_APP, &bar("closeTab", &format!(",\"id\":{private}")));
        assert_eq!(app.tabs.active_id(), normal);
        app.on_android(r#"{"ev":"hidden"}"#);
        assert!(asked(&log, "installQuiet"));
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_build_android_would_refuse_is_said_and_not_downloaded() {
        let (mut app, log) = app();
        app.on_done(checked(Ok(Some(found(true))), true));
        assert_eq!(status(&app)["status"], "blocked");
        app.on_ipc(ABOUT, r#"{"cmd":"downloadUpdate"}"#);
        app.on_android(r#"{"ev":"netFree"}"#);
        assert!(log.jobs.borrow().is_empty());
        assert!(!asked(&log, "netAsk"));
    }

    #[test]
    fn the_answer_of_a_check() {
        let (mut app, _) = app();
        app.on_done(checked(Err("offline".into()), false));
        assert_ne!(status(&app)["status"], "error"); // nobody asked: nothing is shown
        app.on_done(checked(Err("offline".into()), true));
        assert_eq!(status(&app)["message"], "offline");
        app.on_done(checked(Ok(None), true));
        assert_eq!(status(&app)["status"], "up_to_date");
        assert!(app.state.updates.checked_at > 0 && app.state.updates.last_check.is_some());
    }

    #[test]
    fn a_build_made_by_hand_has_no_updates_and_a_web_page_cannot_ask_for_one() {
        let (mut app, log) = app();
        app.on_ipc("https://example.com/", r#"{"cmd":"checkUpdate"}"#);
        app.on_ipc("https://example.com/", r#"{"cmd":"installUpdate"}"#);
        assert!(log.jobs.borrow().is_empty() && !asked(&log, "install"));
        // The rest is about a build made by hand. GitHub's build sets RM_UPDATE_REPO, for the tests too.
        if update::repo().is_none() {
            app.on_android(r#"{"ev":"resume"}"#);
            app.on_ipc(ABOUT, r#"{"cmd":"checkUpdate"}"#);
            assert_eq!(status(&app)["status"], "off");
            assert!(log.jobs.borrow().is_empty());
        }
    }
}
