//! Sign-in for Google Drive and OneDrive using the system browser (OAuth 2.0 + PKCE).
//! The user only logs in to their account. No extra password is involved.
//! Refresh tokens live in the operating system keychain, never in state.json.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{sync::Mutex, time::Duration};

/// Sign-in keys typed into the app (Settings, Backup and Sync). Set at start and whenever they change.
static KEYS: Mutex<Keys> =
    Mutex::new(Keys { google_id: String::new(), google_secret: String::new(), ms_id: String::new() });

#[derive(Clone, Default)]
pub struct Keys {
    pub google_id: String,
    pub google_secret: String,
    pub ms_id: String,
}

pub fn set_keys(k: Keys) {
    if let Ok(mut g) = KEYS.lock() {
        *g = k;
    }
}

fn typed(p: Provider, secret: bool) -> String {
    let Ok(g) = KEYS.lock() else { return String::new() };
    let v = match (p, secret) {
        (Provider::Google, false) => &g.google_id,
        (Provider::Google, true) => &g.google_secret,
        (Provider::OneDrive, _) => &g.ms_id,
    };
    v.trim().to_string()
}

fn clean(v: Option<&'static str>) -> Option<String> {
    v.map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Provider {
    Google,
    OneDrive,
}

impl Provider {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Google Drive" => Some(Self::Google),
            "OneDrive" => Some(Self::OneDrive),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Google => "Google Drive",
            Self::OneDrive => "OneDrive",
        }
    }

    fn env_id(&self) -> &'static str {
        match self {
            Self::Google => "RM_GOOGLE_CLIENT_ID",
            Self::OneDrive => "RM_MS_CLIENT_ID",
        }
    }

    /// Put in when the program was built (GitHub secrets), so nobody has to type it.
    fn built_in_id(&self) -> Option<String> {
        match self {
            Self::Google => clean(option_env!("RM_GOOGLE_CLIENT_ID")),
            Self::OneDrive => clean(option_env!("RM_MS_CLIENT_ID")),
        }
    }

    fn built_in_secret(&self) -> Option<String> {
        match self {
            Self::Google => clean(option_env!("RM_GOOGLE_CLIENT_SECRET")),
            Self::OneDrive => None,
        }
    }

    /// Where the key comes from: "typed" (in the app), "built" (put in when built), "env" (environment variable) or "none".
    pub fn key_source(&self) -> &'static str {
        if !typed(*self, false).is_empty() {
            "typed"
        } else if self.built_in_id().is_some() {
            "built"
        } else if std::env::var(self.env_id()).map(|v| !v.trim().is_empty()).unwrap_or(false) {
            "env"
        } else {
            "none"
        }
    }

    pub fn secret_set(&self) -> bool {
        self.client_secret().is_some()
    }

    /// Typed in the app first, then built in, then the environment variable.
    fn client_id(&self) -> Result<String, String> {
        let t = typed(*self, false);
        if !t.is_empty() {
            return Ok(t);
        }
        if let Some(b) = self.built_in_id() {
            return Ok(b);
        }
        if let Ok(e) = std::env::var(self.env_id()) {
            if !e.trim().is_empty() {
                return Ok(e.trim().to_string());
            }
        }
        Err(format!(
            "{} needs a sign-in key first. Open Settings, Backup and Sync, then Sign-in keys, and paste it there.",
            self.name()
        ))
    }

    /// Google's installed-app clients also expect a client secret (it is not confidential).
    fn client_secret(&self) -> Option<String> {
        match self {
            Self::Google => {
                let t = typed(*self, true);
                if !t.is_empty() {
                    return Some(t);
                }
                self.built_in_secret().or_else(|| {
                    std::env::var("RM_GOOGLE_CLIENT_SECRET")
                        .ok()
                        .map(|v| v.trim().to_string())
                        .filter(|v| !v.is_empty())
                })
            }
            Self::OneDrive => None,
        }
    }

    fn auth_url(&self) -> &'static str {
        match self {
            Self::Google => "https://accounts.google.com/o/oauth2/v2/auth",
            Self::OneDrive => "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
        }
    }

    fn token_url(&self) -> &'static str {
        match self {
            Self::Google => "https://oauth2.googleapis.com/token",
            Self::OneDrive => "https://login.microsoftonline.com/common/oauth2/v2.0/token",
        }
    }

    /// App-folder scopes only: the browser can never see the rest of the user's files.
    fn scope(&self) -> &'static str {
        match self {
            Self::Google => "openid email https://www.googleapis.com/auth/drive.appdata",
            Self::OneDrive => "offline_access User.Read Files.ReadWrite.AppFolder",
        }
    }
}

#[derive(Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
}

pub struct Login {
    pub tokens: Tokens,
    pub account: String,
}

pub fn http_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => format!("HTTP {code}: {}", resp.into_string().unwrap_or_default()),
        other => other.to_string(),
    }
}

fn rand_b64(n: usize) -> String {
    let mut buf = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut buf);
    B64.encode(buf)
}

fn reply(req: tiny_http::Request, text: &str) {
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>RM Browser</title>\
         <body style=\"font-family:system-ui,sans-serif;max-width:30rem;margin:4rem auto;padding:0 1rem\">\
         <h2>{text}</h2><p>You can close this tab and return to the browser.</p>"
    );
    let header = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
    let _ = req.respond(tiny_http::Response::from_string(html).with_header(header));
}

/// Opens the provider's sign-in page in the system browser and waits for the redirect.
/// Blocking: call it from a worker thread.
pub fn sign_in(p: Provider) -> Result<Login, String> {
    let client_id = p.client_id()?;
    let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = server.server_addr().to_ip().ok_or("Could not open a local port")?.port();
    // Microsoft expects the registered "http://localhost" loopback; Google accepts 127.0.0.1.
    let host = if p == Provider::OneDrive { "localhost" } else { "127.0.0.1" };
    let redirect = format!("http://{host}:{port}");

    let verifier = rand_b64(48);
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let state = rand_b64(16);

    let mut auth = url::Url::parse(p.auth_url()).map_err(|e| e.to_string())?;
    {
        let mut q = auth.query_pairs_mut();
        q.append_pair("client_id", &client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &redirect)
            .append_pair("scope", p.scope())
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        if p == Provider::Google {
            q.append_pair("access_type", "offline").append_pair("prompt", "consent");
        }
    }
    open::that(auth.as_str()).map_err(|e| format!("Could not open your browser: {e}"))?;

    let req = server.recv_timeout(Duration::from_secs(180)).map_err(|e| e.to_string())?.ok_or("Sign-in timed out")?;
    let parsed = url::Url::parse(&format!("http://localhost{}", req.url())).map_err(|e| e.to_string())?;
    let param = |k: &str| parsed.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.to_string());

    if param("state").as_deref() != Some(state.as_str()) {
        reply(req, "Sign-in could not be verified");
        return Err("Sign-in could not be verified".into());
    }
    let code = match param("code") {
        Some(c) => c,
        None => {
            let why = param("error").unwrap_or_else(|| "Sign-in was cancelled".into());
            reply(req, "Sign-in was cancelled");
            return Err(why);
        }
    };
    reply(req, "You are signed in");

    let mut form = vec![
        ("client_id", client_id.as_str()),
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("code_verifier", verifier.as_str()),
    ];
    let secret = p.client_secret();
    if let Some(s) = secret.as_deref() {
        form.push(("client_secret", s));
    }
    let tokens: Tokens =
        ureq::post(p.token_url()).send_form(&form).map_err(http_err)?.into_json().map_err(|e| e.to_string())?;

    let bearer = format!("Bearer {}", tokens.access_token);
    let account = match p {
        Provider::Google => {
            let v: serde_json::Value = ureq::get("https://openidconnect.googleapis.com/v1/userinfo")
                .set("Authorization", &bearer)
                .call()
                .map_err(http_err)?
                .into_json()
                .map_err(|e| e.to_string())?;
            v["email"].as_str().unwrap_or("Google account").to_string()
        }
        Provider::OneDrive => {
            let v: serde_json::Value = ureq::get("https://graph.microsoft.com/v1.0/me")
                .set("Authorization", &bearer)
                .call()
                .map_err(http_err)?
                .into_json()
                .map_err(|e| e.to_string())?;
            v["mail"].as_str().or_else(|| v["userPrincipalName"].as_str()).unwrap_or("Microsoft account").to_string()
        }
    };
    Ok(Login { tokens, account })
}

/// Trades the saved refresh token for a short-lived access token.
pub fn access_token(p: Provider) -> Result<String, String> {
    let refresh = load_refresh(p)?;
    let client_id = p.client_id()?;
    let mut form =
        vec![("client_id", client_id.as_str()), ("grant_type", "refresh_token"), ("refresh_token", refresh.as_str())];
    let secret = p.client_secret();
    if let Some(s) = secret.as_deref() {
        form.push(("client_secret", s));
    }
    if p == Provider::OneDrive {
        form.push(("scope", p.scope()));
    }
    let tokens: Tokens =
        ureq::post(p.token_url()).send_form(&form).map_err(http_err)?.into_json().map_err(|e| e.to_string())?;
    Ok(tokens.access_token)
}

fn entry(p: Provider) -> Result<keyring::Entry, String> {
    keyring::Entry::new("rm-browser", p.name()).map_err(|e| e.to_string())
}

pub fn store_refresh(p: Provider, token: &str) -> Result<(), String> {
    entry(p)?.set_password(token).map_err(|e| e.to_string())
}

pub fn load_refresh(p: Provider) -> Result<String, String> {
    entry(p)?.get_password().map_err(|_| "You are signed out. Connect your account again.".to_string())
}

pub fn forget(p: Provider) {
    if let Ok(e) = entry(p) {
        let _ = e.delete_credential();
    }
}
