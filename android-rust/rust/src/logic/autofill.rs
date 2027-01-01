//! Saved passwords and addresses on the phone. The rules (`passwords.rs`) and the encrypted file (`vault.rs`) are the ones
//! of the computer versions. Java draws the list of suggestions and the "Save password?" box outside the web page, and
//! brings the messages of `ui/autofill.js` here with the address of the page that sent them.
//!
//! A saved password reaches one of the browser's own pages only when the person presses Show or Copy. It reaches a web page
//! only after the person tapped a suggestion, and only the site it was saved for.

use super::{App, Host};
use crate::passwords::{self, Save};
use crate::secrets::{self, Sealed, Secrets};
use crate::vault::{self, Vault};
use crate::vault_key;
use serde_json::{json, Value};
use std::{path::PathBuf, time::Instant};

/// The script of the computer versions. On the phone it talks to Java through `rmweb`, not through `window.ipc`, which
/// every frame of a page can reach.
const AUTOFILL_JS: &str = include_str!("../../../../ui/autofill.js");

/// How long a login that was sent waits for a page that shows it worked.
const PENDING_SECONDS: u64 = 40;

/// What `Bridge.java` puts at the start of every web page.
pub fn page_script() -> String {
    format!(
        "(function(){{var L;try{{if(window.top!==window)return;L=window.rmweb}}catch(e){{return}}\
         if(!L||typeof L.postMessage!=='function')return;var post=L.postMessage.bind(L);\
         var __rmChannel={{postMessage:function(m){{post(m)}}}};\n{AUTOFILL_JS}\n}})();"
    )
}

pub struct Auto {
    path: PathBuf,
    vault: Option<Vault>,
    /// Why the file cannot be used, shown in the settings until "Try again".
    err: Option<String>,
    pending: Option<Pending>,
    fill: Option<Fill>,
}

/// A login that was sent and may be saved.
struct Pending {
    tab: u32,
    origin: String,
    user: String,
    pass: String,
    at: Instant,
    asked: bool,
}

/// The list of suggestions that is open.
struct Fill {
    tab: u32,
    origin: String,
    addr: bool,
}

impl Auto {
    pub fn new() -> Auto {
        Auto { path: vault::file_path(), vault: None, err: None, pending: None, fill: None }
    }

    /// The vault, opened the first time it is needed.
    fn vault(&mut self) -> Result<&mut Vault, String> {
        if self.vault.is_none() {
            if let Some(e) = &self.err {
                return Err(e.clone());
            }
            match Vault::open_at(self.path.clone()) {
                Ok(v) => self.vault = Some(v),
                Err(e) => {
                    self.err = Some(e.clone());
                    return Err(e);
                }
            }
        }
        self.vault.as_mut().ok_or_else(|| "The saved passwords are not available.".to_string())
    }

    /// The saved passwords and addresses, locked for a backup.
    /// None: nothing is saved yet, so there is nothing to put in.
    pub(super) fn sealed_secrets(&mut self) -> Result<Option<Sealed>, String> {
        let vt = self.vault()?;
        let lock = vt.data.backup_lock.as_ref().ok_or_else(|| secrets::NOT_SET.to_string())?;
        if !secrets::anything(&vt.data) {
            return Ok(None);
        }
        secrets::seal(lock, &vt.data).map(Some)
    }

    pub(super) fn set_backup_password(&mut self, password: &str) -> Result<(), String> {
        let lock = secrets::lock_from(password)?;
        let vt = self.vault()?;
        vt.data.backup_lock = Some(lock);
        vt.save()
    }

    pub(super) fn forget_backup_password(&mut self) {
        if !self.saved_something() {
            return;
        }
        if let Ok(vt) = self.vault() {
            vt.data.backup_lock = None;
            let _ = vt.save();
        }
    }

    /// Adds what a backup holds (see Vault::merge).
    pub(super) fn merge(&mut self, s: Secrets) -> Result<(usize, usize), String> {
        self.vault()?.merge(s.logins, s.never, s.addresses)
    }

    fn saved_something(&self) -> bool {
        self.path.exists()
    }

    /// What the pages show. A saved password itself is never in here: for the Safety check, only whether it is easy to
    /// guess ("weak") and whether another saved login has the same one ("reused").
    pub fn state(&self) -> Value {
        let empty = self.vault.is_none() && !self.saved_something();
        let data = self.vault.as_ref().map(|v| &v.data);
        let logins: Vec<Value> = data
            .map(|d| {
                let mut uses = std::collections::HashMap::new();
                for l in &d.logins {
                    *uses.entry(l.password.as_str()).or_insert(0) += 1;
                }
                d.logins
                    .iter()
                    .map(|l| {
                        json!({"id": l.id, "origin": l.origin, "host": passwords::host_label(&l.origin),
                               "username": l.username, "time": l.time,
                               "weak": weak(&l.password, &l.username),
                               "reused": uses.get(l.password.as_str()).is_some_and(|n| *n > 1)})
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "ready": self.vault.is_some() || empty,
            "err": self.err,
            "logins": logins,
            "never": data.map(|d| d.never.clone()).unwrap_or_default(),
            "addresses": data.map(|d| serde_json::to_value(&d.addresses).unwrap_or(json!([]))).unwrap_or(json!([])),
        })
    }
}

/// Easy to guess: short, only digits, one sign over and over, one of the best known, or the user name itself.
fn weak(password: &str, username: &str) -> bool {
    const KNOWN: [&str; 12] = [
        "password", "password1", "password123", "passw0rd", "qwerty123", "qwertyuiop", "iloveyou", "abc12345",
        "welcome1", "admin123", "letmein1", "1q2w3e4r",
    ];
    let p = password.to_lowercase();
    let length = p.chars().count();
    let first = p.chars().next();
    let name = username.to_lowercase();
    length < 8
        || (length < 12 && p.chars().all(|c| c.is_ascii_digit()))
        || p.chars().all(|c| Some(c) == first)
        || KNOWN.contains(&p.as_str())
        || (!name.is_empty() && (p == name || name.split('@').next() == Some(p.as_str())))
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

fn id_of(v: &Value) -> u32 {
    v["id"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

/// A JavaScript string literal.
fn js(text: &str) -> String {
    Value::from(text).to_string()
}

impl<H: Host> App<H> {
    /// The key of the saved passwords arrived (or did not).
    pub(super) fn vault_key(&mut self, v: &Value) {
        vault_key::set(vault_key::from_hex(str_of(v, "hex")));
        self.auto.err = None;
        self.refresh_page();
    }

    /// The front page's site, when it may have logins.
    fn front_origin(&self) -> Option<String> {
        passwords::site_origin(&self.tabs.active().url)
    }

    /// A message of `ui/autofill.js`. `source` is the address the web view says sent it, not something in the message.
    pub(super) fn web_message(&mut self, v: &Value) {
        let body = str_of(v, "body");
        if v["main"].as_bool() != Some(true) || body.len() >= 4096 {
            return;
        }
        let Some(text) = body.strip_prefix(passwords::WEB_PREFIX) else { return };
        let Some(origin) = passwords::site_origin(str_of(v, "origin")) else { return };
        if self.front_origin().as_deref() != Some(origin.as_str()) {
            return;
        }
        let m: Value = match serde_json::from_str(text) {
            Ok(m) => m,
            Err(_) => return,
        };
        match str_of(&m, "t") {
            "focus" => self.field_focused(&origin, str_of(&m, "k") == "addr"),
            "hide" => self.hide_suggestions(),
            "cred" => self.login_sent(&origin, str_of(&m, "u"), str_of(&m, "p")),
            "loaded" => self.after_login(m["pw"].as_bool().unwrap_or(true)),
            _ => {}
        }
    }

    pub(super) fn hide_suggestions(&mut self) {
        if self.auto.fill.take().is_some() {
            self.phone(json!({ "do": "suggestHide" }));
        }
    }

    /// A login or address field got focus: show the saved ones, outside the page.
    fn field_focused(&mut self, origin: &str, addr: bool) {
        let s = &self.state.settings;
        let on = if addr { s.autofill_addresses } else { s.autofill_passwords };
        // nothing is saved yet: nothing to suggest, and the file is not touched
        if !on || !self.auto.saved_something() {
            return;
        }
        let Ok(vt) = self.auto.vault() else { return };
        let items: Vec<Value> = if addr {
            vt.data
                .addresses
                .iter()
                .map(|a| {
                    let sub = passwords::address_line("", &a.street, &a.city, &a.email);
                    if a.name.is_empty() {
                        json!({"id": a.id, "label": sub, "sub": ""})
                    } else {
                        json!({"id": a.id, "label": a.name, "sub": sub})
                    }
                })
                .collect()
        } else {
            passwords::matches(&vt.rows(), origin)
                .into_iter()
                .filter_map(|id| vt.login(id))
                .map(|l| {
                    let label = if l.username.is_empty() { "(no user name)" } else { &l.username };
                    json!({"id": l.id, "label": label, "sub": "••••••••"})
                })
                .collect()
        };
        if items.is_empty() {
            return;
        }
        self.auto.fill = Some(Fill { tab: self.tabs.active_id(), origin: origin.to_string(), addr });
        self.phone(json!({
            "do": "suggest",
            "host": passwords::host_label(origin),
            "addr": addr,
            "items": items,
            "theme": self.state.settings.theme,
        }));
    }

    /// The person tapped a suggestion: fill it, if the tab still shows the same site.
    pub(super) fn suggestion_picked(&mut self, v: &Value) {
        let item = id_of(v);
        let Some(ctx) = self.auto.fill.take() else { return };
        self.phone(json!({ "do": "suggestHide" }));
        if ctx.tab != self.tabs.active_id() || self.front_origin().as_deref() != Some(ctx.origin.as_str()) {
            return;
        }
        let Some(vt) = self.auto.vault.as_ref() else { return };
        let origin = js(&ctx.origin);
        let call = if ctx.addr {
            let Some(a) = vt.data.addresses.iter().find(|a| a.id == item) else { return };
            let a = serde_json::to_value(a).unwrap_or(Value::Null);
            format!("window.__rmFillAddr&&window.__rmFillAddr({origin},{a})")
        } else {
            // a login is only ever filled into the site it was saved for
            let Some(l) = vt.login(item).filter(|l| l.origin == ctx.origin) else { return };
            format!("window.__rmFillLogin&&window.__rmFillLogin({origin},{},{})", js(&l.username), js(&l.password))
        };
        // checked again in the page, where nothing can change the answer: the page may have changed since
        self.host.eval(&format!("if(location.origin==={origin}){{{call}}}"));
    }

    /// A login form was sent: kept until the page shows that the login worked.
    fn login_sent(&mut self, origin: &str, user: &str, pass: &str) {
        let (Some(user), Some(pass)) = (passwords::clean_username(user), passwords::clean_password(pass)) else {
            return;
        };
        // with no file there is nothing saved and no never-list
        if self.auto.saved_something() && self.auto.vault().is_err() {
            return;
        }
        let never = self.auto.vault.as_ref().map(|v| v.data.never.clone()).unwrap_or_default();
        let private = self.tabs.active().private;
        if !passwords::may_offer(private, self.state.settings.offer_save_passwords, &never, origin) {
            return;
        }
        let rows = self.auto.vault.as_ref().map(|v| v.rows()).unwrap_or_default();
        let kind = passwords::classify(&rows, origin, &user, &pass);
        drop(rows);
        self.auto.pending = match kind {
            Save::Same => None,
            _ => Some(Pending {
                tab: self.tabs.active_id(),
                origin: origin.to_string(),
                user,
                pass,
                at: Instant::now(),
                asked: false,
            }),
        };
    }

    /// A page finished loading. A login was just sent and this page asks for no password: it probably worked.
    fn after_login(&mut self, has_password_field: bool) {
        let tab = self.tabs.active_id();
        let Some(p) = self.auto.pending.as_mut() else { return };
        if p.tab != tab || p.asked {
            return;
        }
        if p.at.elapsed().as_secs() > PENDING_SECONDS {
            self.auto.pending = None;
            return;
        }
        if has_password_field {
            return;
        }
        p.asked = true;
        let (origin, user) = (p.origin.clone(), p.user.clone());
        let update = self
            .auto
            .vault
            .as_ref()
            .map(|v| v.data.logins.iter().any(|l| l.origin == origin && l.username == user))
            .unwrap_or(false);
        self.phone(json!({"do": "askSave", "host": passwords::host_label(&origin), "user": user, "update": update}));
    }

    /// The answer to "Save password?": "save", "never", or anything else for not now.
    pub(super) fn save_answer(&mut self, v: &Value) {
        let Some(p) = self.auto.pending.take() else { return };
        if !p.asked {
            self.auto.pending = Some(p);
            return;
        }
        let done = match str_of(v, "answer") {
            "save" => self.auto.vault().and_then(|vt| vt.add_login(&p.origin, &p.user, &p.pass, &now())).map(|_| ()),
            "never" => self.auto.vault().and_then(|vt| vt.add_never(&p.origin)),
            _ => return,
        };
        if let Err(e) = done {
            self.toast(&e);
        }
        self.refresh_page();
    }

    /// A message for the browser's own page. The page checks where it is first: it may have been left meanwhile.
    pub(super) fn to_page(&self, msg: &str) {
        self.host.eval(&format!(
            "if(location.origin==={}){{window.__recv&&window.__recv({msg})}}",
            js(crate::rules::ORIGIN)
        ));
    }

    /// The buttons of the Passwords, Addresses and Autofill pages.
    pub(super) fn vault_command(&mut self, cmd: &str, v: &Value) {
        match cmd {
            "vaultOpen" | "vaultRetry" => {
                if cmd == "vaultRetry" {
                    self.auto.vault = None;
                    self.auto.err = None;
                }
                if self.auto.saved_something() {
                    let _ = self.auto.vault(); // the page shows why it did not open
                }
            }
            // only for a file that cannot be opened: delete it and start with an empty list
            "vaultReset" => match std::fs::remove_file(&self.auto.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => self.toast(&e.to_string()),
                _ => {
                    self.auto.vault = None;
                    self.auto.err = None;
                    self.auto.pending = None;
                    // so that the next backup leaves the copy in OneDrive alone
                    self.state.backup.items.passwords = false;
                    self.state.save();
                    self.push_state();
                    self.toast("Saved passwords and addresses deleted");
                }
            },
            "pwAdd" => {
                let Some(origin) = passwords::origin_from_input(str_of(v, "site")) else {
                    return self.toast(
                        "Enter a website address, such as example.com. Only secure (https) sites can be saved.",
                    );
                };
                let Some(user) = passwords::clean_username(str_of(v, "username")) else {
                    return self.toast("That user name is not valid.");
                };
                let Some(pass) = passwords::clean_password(str_of(v, "password")) else {
                    return self.toast("Enter a password.");
                };
                match self.auto.vault().and_then(|vt| vt.add_login(&origin, &user, &pass, &now())) {
                    Ok(_) => {
                        self.to_page(r#"{"type":"pwSaved"}"#);
                        self.toast("Password saved");
                    }
                    Err(e) => self.toast(&e),
                }
            }
            "pwEdit" => {
                let Some(user) = passwords::clean_username(str_of(v, "username")) else {
                    return self.toast("That user name is not valid.");
                };
                let raw = str_of(v, "password");
                let pass = if raw.is_empty() {
                    None
                } else {
                    match passwords::clean_password(raw) {
                        Some(p) => Some(p),
                        None => return self.toast("That password is not valid."),
                    }
                };
                match self.auto.vault().and_then(|vt| vt.edit_login(id_of(v), &user, pass.as_deref(), &now())) {
                    Ok(()) => {
                        self.to_page(r#"{"type":"pwSaved"}"#);
                        self.toast("Password updated");
                    }
                    Err(e) => self.toast(&e),
                }
            }
            "pwDelete" => {
                if let Err(e) = self.auto.vault().and_then(|vt| vt.delete_login(id_of(v))) {
                    self.toast(&e);
                }
            }
            "pwNeverRemove" => {
                if let Err(e) = self.auto.vault().and_then(|vt| vt.remove_never(str_of(v, "origin"))) {
                    self.toast(&e);
                }
            }
            // the one way a saved password reaches a page of the browser: the person pressed Show or Copy
            "pwReveal" => {
                let id = id_of(v);
                let password = self.auto.vault().ok().and_then(|vt| vt.login(id).map(|l| l.password.clone()));
                return match password {
                    Some(p) => {
                        let copy = v["copy"].as_bool().unwrap_or(false);
                        self.to_page(&json!({"type": "pwSecret", "id": id, "password": p, "copy": copy}).to_string());
                    }
                    None => self.toast("That password is not saved any more."),
                };
            }
            "addrSave" => {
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
                match self.auto.vault().and_then(|vt| vt.save_address(id_of(v), a)) {
                    Ok(()) => self.to_page(r#"{"type":"addrSaved"}"#),
                    Err(e) => self.toast(&e),
                }
            }
            "addrDelete" => {
                if let Err(e) = self.auto.vault().and_then(|vt| vt.delete_address(id_of(v))) {
                    self.toast(&e);
                }
            }
            _ => return,
        }
        self.push_state();
    }
}

fn now() -> String {
    crate::state::now_human()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, Log, WEB};
    use super::*;

    const SITE: &str = "https://example.com";
    const KEY: &str = "0f0e0d0c0b0a09080706050403020100000102030405060708090a0b0c0d0e0f";
    const PAGE: &str = "http://app.localhost/passwords";

    fn start() -> (App<Log>, Log) {
        let (mut app, log) = app();
        app.on_android(&json!({"ev": "key", "hex": KEY}).to_string());
        (app, log)
    }

    fn go(app: &mut App<Log>, url: &str) {
        app.on_android(&json!({"ev": "open", "url": url}).to_string());
        app.on_page_load(true, url);
        app.on_page_load(false, url);
    }

    fn web(app: &mut App<Log>, origin: &str, msg: Value) {
        let body = format!("{}{msg}", passwords::WEB_PREFIX);
        app.on_android(&json!({"ev": "web", "origin": origin, "main": true, "body": body}).to_string());
    }

    fn last_ask(log: &Log, what: &str) -> Option<Value> {
        log.asks.borrow().iter().rev().map(|s| serde_json::from_str::<Value>(s).unwrap()).find(|v| v["do"] == what)
    }

    fn page(app: &mut App<Log>, body: Value) {
        app.say(PAGE, &body.to_string());
    }

    fn evals(log: &Log) -> String {
        log.evals.borrow().join("\n")
    }

    fn sign_in(app: &mut App<Log>, user: &str, pass: &str) {
        web(app, SITE, json!({"t": "cred", "u": user, "p": pass}));
        web(app, SITE, json!({"t": "loaded", "pw": false}));
    }

    #[test]
    fn which_passwords_the_safety_check_calls_weak() {
        for (password, user) in [
            ("abc123", "a"), ("12345678901", "a"), ("aaaaaaaaaa", "a"), ("Password123", "a"),
            ("karimuddin", "karimuddin"), ("karimuddin", "KarimUddin@example.com"),
        ] {
            assert!(weak(password, user), "{password} {user}");
        }
        for (password, user) in [("correct horse battery", "a"), ("x9$kQ2!mZp", ""), ("918273645546", "a")] {
            assert!(!weak(password, user), "{password} {user}");
        }
    }

    #[test]
    fn the_safety_check_is_told_flags_and_never_a_password() {
        let (mut app, log) = start();
        for (site, password) in [("a.example", "Same-long-one-77"), ("b.example", "Same-long-one-77"), ("c.example", "tiny")] {
            page(&mut app, json!({"cmd": "pwAdd", "site": site, "username": "me", "password": password}));
        }
        let state = app.auto.state();
        let mut flags: Vec<(String, bool, bool)> = state["logins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["host"].as_str().unwrap().to_string(), l["weak"] == true, l["reused"] == true))
            .collect();
        flags.sort();
        assert_eq!(flags, [
            ("a.example".to_string(), false, true),
            ("b.example".to_string(), false, true),
            ("c.example".to_string(), true, false),
        ]);
        let shown = state.to_string() + &log.evals.borrow().join(" ");
        assert!(!shown.contains("Same-long-one-77") && !shown.contains("tiny"));

        // Settings is told whether this is the default browser, and asks the phone for the rest
        app.on_android(r#"{"ev":"default","is":false}"#);
        assert!(app.state_json().contains("\"default_browser\":{\"status\":\"no\"}"));
        for c in ["defaultMake", "defaultSettings"] {
            page(&mut app, json!({ "cmd": c }));
            assert!(last_ask(&log, c).is_some(), "{c}");
        }
    }

    #[test]
    fn a_login_is_offered_saved_suggested_and_filled() {
        let (mut app, log) = start();
        go(&mut app, WEB);
        sign_in(&mut app, "me", "s3cret\"</script>");
        let q = last_ask(&log, "askSave").expect("asked");
        assert_eq!((q["host"].as_str(), q["update"].as_bool()), (Some("example.com"), Some(false)));
        app.on_android(r#"{"ev":"saveAnswer","answer":"save"}"#);
        web(&mut app, SITE, json!({"t": "focus", "k": "login"}));
        let s = last_ask(&log, "suggest").expect("suggested");
        assert_eq!(s["items"][0]["label"], "me");
        assert!(!s.to_string().contains("s3cret"), "the list never holds a password");
        let id = s["items"][0]["id"].clone();
        log.evals.borrow_mut().clear();
        app.on_android(&json!({"ev": "pick", "id": id}).to_string());
        let ran = evals(&log);
        assert!(ran.starts_with("if(location.origin===\"https://example.com\"){window.__rmFillLogin"), "{ran}");
        assert!(ran.contains("s3cret\\\"</script>"));
        // the same login again is not asked about; a changed password is an update
        let asks = log.asks.borrow().len();
        sign_in(&mut app, "me", "s3cret\"</script>");
        assert_eq!(log.asks.borrow().len(), asks);
        sign_in(&mut app, "me", "newer");
        assert_eq!(last_ask(&log, "askSave").unwrap()["update"], true);
    }

    #[test]
    fn nothing_is_filled_after_the_site_changed() {
        let (mut app, log) = start();
        go(&mut app, WEB);
        sign_in(&mut app, "me", "pw-one");
        app.on_android(r#"{"ev":"saveAnswer","answer":"save"}"#);
        web(&mut app, SITE, json!({"t": "focus", "k": "login"}));
        let id = last_ask(&log, "suggest").unwrap()["items"][0]["id"].clone();
        go(&mut app, "https://other.example/");
        assert!(last_ask(&log, "suggestHide").is_some());
        log.evals.borrow_mut().clear();
        app.on_android(&json!({"ev": "pick", "id": id}).to_string());
        assert!(!evals(&log).contains("pw-one"));
        // and the other site is offered nothing
        let n = log.asks.borrow().len();
        web(&mut app, "https://other.example", json!({"t": "focus", "k": "login"}));
        assert_eq!(log.asks.borrow().len(), n);
    }

    #[test]
    fn messages_from_elsewhere_are_dropped() {
        let (mut app, log) = start();
        go(&mut app, WEB);
        // another site than the one in front, a frame, and a page that goes the ipc way
        web(&mut app, "https://evil.example", json!({"t": "cred", "u": "a", "p": "b"}));
        web(&mut app, "https://evil.example", json!({"t": "loaded", "pw": false}));
        let body = format!("{}{}", passwords::WEB_PREFIX, json!({"t": "cred", "u": "a", "p": "b"}));
        app.on_android(&json!({"ev": "web", "origin": SITE, "main": false, "body": body}).to_string());
        web(&mut app, SITE, json!({"t": "loaded", "pw": false}));
        assert!(last_ask(&log, "askSave").is_none());
        app.say(WEB, r#"{"cmd":"pwReveal","id":1}"#);
        app.say(WEB, r#"{"cmd":"vaultReset"}"#);
        assert!(!evals(&log).contains("pwSecret"));
    }

    #[test]
    fn a_login_that_failed_or_is_private_is_not_offered() {
        let (mut app, log) = start();
        go(&mut app, WEB);
        web(&mut app, SITE, json!({"t": "cred", "u": "me", "p": "wrong"}));
        web(&mut app, SITE, json!({"t": "loaded", "pw": true}));
        assert!(last_ask(&log, "askSave").is_none());
        app.on_bar("newPrivateTab", &json!({}));
        app.navigate(WEB);
        app.on_page_load(true, WEB);
        app.on_page_load(false, WEB);
        assert!(app.tabs.active().private);
        sign_in(&mut app, "me", "private");
        assert!(last_ask(&log, "askSave").is_none());
    }

    #[test]
    fn the_pages_add_show_and_delete() {
        let (mut app, log) = start();
        go(&mut app, PAGE);
        page(&mut app, json!({"cmd": "pwAdd", "site": "example.com", "username": "me", "password": "hunter2"}));
        let st = app.auto.state();
        assert_eq!(st["logins"][0]["host"], "example.com");
        assert!(!st.to_string().contains("hunter2"));
        let id = st["logins"][0]["id"].clone();
        log.evals.borrow_mut().clear();
        page(&mut app, json!({"cmd": "pwReveal", "id": id, "copy": true}));
        assert!(evals(&log).contains("if(location.origin===\"http://app.localhost\")"));
        assert!(evals(&log).contains("hunter2"));
        page(&mut app, json!({"cmd": "addrSave", "id": 0, "a": {"name": "A Person", "city": "Dhaka"}}));
        assert_eq!(app.auto.state()["addresses"][0]["city"], "Dhaka");
        page(&mut app, json!({"cmd": "pwDelete", "id": id}));
        assert_eq!(app.auto.state()["logins"], json!([]));
        // the file is encrypted
        let bytes = std::fs::read(&app.auto.path).unwrap();
        assert!(!bytes.windows(8).any(|w| w == b"A Person"));
    }

    #[test]
    fn without_the_key_nothing_is_written_over() {
        let (mut app, log) = start();
        go(&mut app, PAGE);
        page(&mut app, json!({"cmd": "pwAdd", "site": "example.com", "username": "me", "password": "keep"}));
        let before = std::fs::read(&app.auto.path).unwrap();
        // the next start, and the phone gives another key
        app.auto = Auto { path: app.auto.path.clone(), vault: None, err: None, pending: None, fill: None };
        app.on_android(&json!({"ev": "key", "hex": "a".repeat(64)}).to_string());
        page(&mut app, json!({"cmd": "vaultOpen"}));
        assert_eq!(app.auto.state()["ready"], false);
        assert!(app.auto.state()["err"].as_str().unwrap().contains("Android Keystore"));
        page(&mut app, json!({"cmd": "pwAdd", "site": "other.example", "username": "x", "password": "y"}));
        assert_eq!(std::fs::read(&app.auto.path).unwrap(), before);
        // no key at all
        app.on_android(r#"{"ev":"key"}"#);
        page(&mut app, json!({"cmd": "vaultRetry"}));
        assert_eq!(app.auto.state()["ready"], false);
        page(&mut app, json!({"cmd": "vaultReset"}));
        assert_eq!(app.auto.state()["ready"], true);
        assert!(!evals(&log).contains("keep"));
    }

    #[test]
    fn the_page_script_uses_its_own_channel() {
        let s = page_script();
        assert!(s.contains("window.rmweb") && s.contains("var __rmChannel="));
        assert!(AUTOFILL_JS.contains("__rmChannel"), "autofill.js looks for the channel");
    }
}
