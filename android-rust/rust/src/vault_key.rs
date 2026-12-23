//! The key of the saved passwords on the phone. `Bridge.java` makes 32 random bytes once, keeps them encrypted by a key of
//! the Android Keystore, and hands them to the program when it starts. They are only ever in memory here.
//! (The computer versions have their own version of this file: `src/vault_key.rs`.)

#[cfg(not(test))]
use std::sync::Mutex;

pub const WRONG_KEY: &str =
    "The saved passwords could not be opened: the key in the Android Keystore does not fit the file.";

#[cfg(not(test))]
static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);

// every test runs on its own thread and gets its own "phone"
#[cfg(test)]
thread_local!(static KEY: std::cell::Cell<Option<[u8; 32]>> = std::cell::Cell::new(None));

pub fn set(key: Option<[u8; 32]>) {
    #[cfg(not(test))]
    {
        *KEY.lock().unwrap_or_else(|e| e.into_inner()) = key;
    }
    #[cfg(test)]
    KEY.with(|k| k.set(key));
}

fn get() -> Option<[u8; 32]> {
    #[cfg(not(test))]
    {
        *KEY.lock().unwrap_or_else(|e| e.into_inner())
    }
    #[cfg(test)]
    KEY.with(|k| k.get())
}

/// 64 hex digits, as `Bridge.java` sends them.
pub fn from_hex(text: &str) -> Option<[u8; 32]> {
    let b = text.as_bytes();
    if b.len() != 64 {
        return None;
    }
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = digit(b[2 * i])? * 16 + digit(b[2 * i + 1])?;
    }
    Some(out)
}

/// The key. On the phone it is made by Java, so `create` changes nothing here: Java never replaces a key it has kept.
pub fn load(_create: bool) -> Result<[u8; 32], String> {
    get().ok_or_else(|| {
        "The Android Keystore did not give RM Browser its key, so saved passwords cannot be used.".to_string()
    })
}
