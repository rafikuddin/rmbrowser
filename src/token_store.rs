//! Where a computer keeps the OneDrive sign-in: the system keychain. The phone app has its own version of this file.

/// Nothing extra on the page the sign-in ends on: the person closes the tab and returns to the browser.
pub const AFTER_SIGN_IN: &str = "";

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("rm-browser", name).map_err(|e| e.to_string())
}

pub fn save(name: &str, token: &str) -> Result<(), String> {
    entry(name)?.set_password(token).map_err(|e| e.to_string())
}

pub fn load(name: &str) -> Option<String> {
    entry(name).ok()?.get_password().ok()
}

pub fn delete(name: &str) {
    if let Ok(e) = entry(name) {
        let _ = e.delete_credential();
    }
}
