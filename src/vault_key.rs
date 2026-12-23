//! The key of the saved passwords on a computer: 32 random bytes kept by the system keychain (Windows Credential
//! Manager, the macOS Keychain, the Secret Service on Linux). The phone app has its own version of this file.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::RngCore;

pub const WRONG_KEY: &str =
    "The saved passwords could not be opened: the key in the system keychain does not fit the file.";

fn key_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("rm-browser", "vault-key").map_err(|e| e.to_string())
}

fn decode_key(s: &str) -> Result<[u8; 32], String> {
    B64.decode(s.trim())
        .ok()
        .and_then(|v| <[u8; 32]>::try_from(v).ok())
        .ok_or_else(|| "The key in the system keychain is not valid.".to_string())
}

/// The key from the keychain. With `create` a new one is made when there is none (only done when there is no file
/// yet: a file without its key can never be opened again, so it is never replaced by a new key).
pub fn load(create: bool) -> Result<[u8; 32], String> {
    let e = key_entry()?;
    match e.get_password() {
        Ok(s) => decode_key(&s),
        Err(keyring::Error::NoEntry) if create => {
            let mut k = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut k);
            e.set_password(&B64.encode(k))
                .map_err(|err| format!("The system keychain would not keep the key: {err}"))?;
            // Make sure it really was kept: a file made with a key that is lost cannot be opened again.
            match e.get_password() {
                Ok(s) if decode_key(&s).ok() == Some(k) => Ok(k),
                _ => Err("The system keychain did not keep the key, so nothing can be saved safely.".to_string()),
            }
        }
        Err(keyring::Error::NoEntry) => {
            Err("The key for the saved passwords is not in the system keychain, so the file cannot be opened."
                .to_string())
        }
        Err(err) => Err(format!("The system keychain did not answer: {err}")),
    }
}
