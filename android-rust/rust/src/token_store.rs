//! Where the phone keeps the OneDrive sign-in: a file in the app's own folder, encrypted with the same key as the saved
//! passwords (that key is kept by the Android Keystore). The computer versions have their own version of this file.

use crate::{vault, vault_key};
use std::path::PathBuf;

/// The sign-in happens in another browser app: this brings the person back.
pub const AFTER_SIGN_IN: &str = "<p><a href=\"rmbrowser://done\" style=\"display:inline-block;padding:.7rem 1.2rem;\
border-radius:.6rem;background:#0b6e5f;color:#fff;text-decoration:none\">Open RM Browser</a></p>";

fn path(name: &str) -> PathBuf {
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("rm-browser").join(format!("{safe}.bin"))
}

pub fn save(name: &str, token: &str) -> Result<(), String> {
    save_at(path(name), token)
}

pub fn save_at(file: PathBuf, token: &str) -> Result<(), String> {
    let key = vault_key::load(false)?;
    let bytes = vault::seal(&key, token.as_bytes())?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(file, bytes).map_err(|e| e.to_string())
}

pub fn load(name: &str) -> Option<String> {
    load_at(path(name))
}

pub fn load_at(file: PathBuf) -> Option<String> {
    let key = vault_key::load(false).ok()?;
    let plain = vault::unseal(&key, &std::fs::read(file).ok()?).ok()?;
    String::from_utf8(plain).ok()
}

pub fn delete(name: &str) {
    let _ = std::fs::remove_file(path(name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_in_is_kept_encrypted() {
        let file = std::env::temp_dir().join(format!("rmphone-token-{}.bin", std::process::id()));
        vault_key::set(Some([7; 32]));
        save_at(file.clone(), "refresh-me").unwrap();
        assert!(!std::fs::read(&file).unwrap().windows(7).any(|w| w == b"refresh"));
        assert_eq!(load_at(file.clone()).as_deref(), Some("refresh-me"));
        vault_key::set(Some([8; 32]));
        assert_eq!(load_at(file.clone()), None);
        vault_key::set(None);
        assert!(save_at(file.clone(), "x").is_err());
        let _ = std::fs::remove_file(file);
    }
}
