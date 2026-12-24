//! Sign-in for OneDrive in a browser tab (OAuth 2.0 + PKCE, redirect back to a local port).
//! The user only logs in to their Microsoft account. No extra password is involved.
//! Refresh tokens never go into state.json: computers keep them in the system keychain, the phone app in an encrypted file.

use crate::token_store;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

/// The Microsoft application (client) ID of RM Browser, built in so nobody has to type anything. It is a public
/// identifier, not a secret: it is part of every sign-in address. A developer who wants to try their own app
/// registration can set the environment variable `RM_MS_CLIENT_ID` when starting the browser.
const MS_CLIENT_ID: &str = "5ec681a8-7ac2-41b6-ad32-dca011f0bb83";

/// Where backups can be kept. Google Drive used to be one of them and was removed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Provider {
    OneDrive,
}

impl Provider {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "OneDrive" => Some(Self::OneDrive),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::OneDrive => "OneDrive",
        }
    }

    fn client_id(&self) -> Result<String, String> {
        match std::env::var("RM_MS_CLIENT_ID") {
            Ok(e) if !e.trim().is_empty() => Ok(e.trim().to_string()),
            _ => Ok(MS_CLIENT_ID.to_string()),
        }
    }

    fn auth_url(&self) -> &'static str {
        match self {
            Self::OneDrive => "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
        }
    }

    fn token_url(&self) -> &'static str {
        match self {
            Self::OneDrive => "https://login.microsoftonline.com/common/oauth2/v2.0/token",
        }
    }

    /// App-folder scopes only: the browser can never see the rest of the user's files.
    fn scope(&self) -> &'static str {
        match self {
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

/// The page the sign-in redirect lands on. `detail` (why it failed) is shown as text, never as markup; `ending` is our
/// own markup under it.
fn reply(req: tiny_http::Request, title: &str, detail: Option<&str>, ending: &str) {
    let more = detail.map(|d| format!("<p>{}</p>", crate::textutil::html_escape(d))).unwrap_or_default();
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>RM Browser</title>\
         <body style=\"font-family:system-ui,sans-serif;max-width:30rem;margin:4rem auto;padding:0 1rem\">\
         <h2>{}</h2>{more}{ending}",
        crate::textutil::html_escape(title)
    );
    let header = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
    let _ = req.respond(tiny_http::Response::from_string(html).with_header(header));
}

/// Shows the provider's sign-in page (`show` gets its address and says if it could show it: RM Browser opens it in a tab
/// of its own, so no other browser has to be chosen) and waits for the redirect back to this computer.
/// Blocking: call it from a worker thread.
pub fn sign_in(p: Provider, show: impl FnOnce(String) -> Result<(), String>) -> Result<Login, String> {
    let ending = format!("<p>You can close this tab and return to the browser.</p>{}", token_store::AFTER_SIGN_IN);
    sign_in_ending(p, &ending, Duration::from_secs(180), show)
}

/// `sign_in` with its own words under the result and its own time to wait, for a sign-in shown in the browser itself.
pub fn sign_in_ending(
    p: Provider,
    ending: &str,
    wait: Duration,
    show: impl FnOnce(String) -> Result<(), String>,
) -> Result<Login, String> {
    let client_id = p.client_id()?;
    let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = server.server_addr().to_ip().ok_or("Could not open a local port")?.port();
    // Microsoft expects the registered "http://localhost" loopback.
    let redirect = format!("http://localhost:{port}");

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
            // Always ask which account, so an account that was signed in before is never picked silently.
            .append_pair("prompt", "select_account")
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
    }
    show(auth.to_string())?;

    let req = server.recv_timeout(wait).map_err(|e| e.to_string())?.ok_or("Sign-in timed out")?;
    let parsed = url::Url::parse(&format!("http://localhost{}", req.url())).map_err(|e| e.to_string())?;
    let param = |k: &str| parsed.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.to_string());

    if param("state").as_deref() != Some(state.as_str()) {
        reply(req, "Sign-in could not be verified", None, ending);
        return Err("Sign-in could not be verified".into());
    }
    let code = match param("code") {
        Some(c) => c,
        None => {
            // Microsoft says why in `error` and `error_description`: that text is what lets a problem be fixed, so it is
            // kept (and shown in the dialog). Closing the window or saying no is not a problem.
            let problem =
                crate::textutil::sign_in_problem(param("error").as_deref(), param("error_description").as_deref());
            return match problem {
                Some(why) => {
                    reply(req, "Sign-in did not work", Some(&why), ending);
                    Err(why)
                }
                None => {
                    reply(req, "Sign-in was cancelled", None, ending);
                    Err("Sign-in was cancelled".into())
                }
            };
        }
    };
    reply(req, "You are signed in", None, ending);

    let form = vec![
        ("client_id", client_id.as_str()),
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("code_verifier", verifier.as_str()),
    ];
    let tokens: Tokens =
        ureq::post(p.token_url()).send_form(&form).map_err(http_err)?.into_json().map_err(|e| e.to_string())?;

    let bearer = format!("Bearer {}", tokens.access_token);
    let v: serde_json::Value = ureq::get("https://graph.microsoft.com/v1.0/me")
        .set("Authorization", &bearer)
        .call()
        .map_err(http_err)?
        .into_json()
        .map_err(|e| e.to_string())?;
    let account =
        v["mail"].as_str().or_else(|| v["userPrincipalName"].as_str()).unwrap_or("Microsoft account").to_string();
    Ok(Login { tokens, account })
}

/// Trades the saved refresh token for a short-lived access token.
pub fn access_token(p: Provider) -> Result<String, String> {
    let refresh = load_refresh(p)?;
    let client_id = p.client_id()?;
    let form = vec![
        ("client_id", client_id.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.as_str()),
        ("scope", p.scope()),
    ];
    let tokens: Tokens =
        ureq::post(p.token_url()).send_form(&form).map_err(http_err)?.into_json().map_err(|e| e.to_string())?;
    Ok(tokens.access_token)
}

// Where the refresh token is kept differs: `token_store.rs` is the system keychain on computers, and the phone app has
// its own (an encrypted file).

pub fn store_refresh(p: Provider, token: &str) -> Result<(), String> {
    token_store::save(p.name(), token)
}

pub fn load_refresh(p: Provider) -> Result<String, String> {
    token_store::load(p.name()).ok_or_else(|| "You are signed out. Connect your account again.".to_string())
}

pub fn forget(p: Provider) {
    token_store::delete(p.name());
}

/// Google Drive backup was removed. If a computer was connected to it, the saved sign-in is removed from the keychain.
pub fn forget_google() {
    token_store::delete("Google Drive");
}
