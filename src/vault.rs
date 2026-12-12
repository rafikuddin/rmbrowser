//! The saved passwords and addresses. They live in one file, `vault.bin` in the browser's data folder, encrypted with
//! ChaCha20-Poly1305. The key is 32 random bytes kept in the system keychain (Windows Credential Manager, macOS
//! Keychain, the Linux secret service), never next to the file. The file layout is in passwords.rs.
//!
//! Passwords are not part of the cloud backup: this file never leaves the computer.

use crate::passwords::{self, Row, NONCE_LEN};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Key, Nonce,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const MAX_LOGINS: usize = 5000;
const MAX_ADDRESSES: usize = 50;
const MAX_NEVER: usize = 1000;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Login {
    pub id: u32,
    pub origin: String,
    pub username: String,
    pub password: String,
    /// When it was saved, as a short text for the list.
    pub time: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Address {
    pub id: u32,
    pub name: String,
    pub org: String,
    pub street: String,
    pub city: String,
    pub state: String,
    pub postal: String,
    pub country: String,
    pub phone: String,
    pub email: String,
}

impl Address {
    /// Every text of the address is cleaned and cut to its limit (see passwords::ADDRESS_FIELDS).
    pub fn cleaned(mut self) -> Address {
        let lim = |k: &str| passwords::ADDRESS_FIELDS.iter().find(|f| f.0 == k).map(|f| f.2).unwrap_or(100);
        self.name = passwords::clean_field(&self.name, lim("name"));
        self.org = passwords::clean_field(&self.org, lim("org"));
        self.street = passwords::clean_field(&self.street, lim("street"));
        self.city = passwords::clean_field(&self.city, lim("city"));
        self.state = passwords::clean_field(&self.state, lim("state"));
        self.postal = passwords::clean_field(&self.postal, lim("postal"));
        self.country = passwords::clean_field(&self.country, lim("country"));
        self.phone = passwords::clean_field(&self.phone, lim("phone"));
        self.email = passwords::clean_field(&self.email, lim("email"));
        self
    }

    pub fn is_empty(&self) -> bool {
        [
            &self.name,
            &self.org,
            &self.street,
            &self.city,
            &self.state,
            &self.postal,
            &self.country,
            &self.phone,
            &self.email,
        ]
        .iter()
        .all(|s| s.is_empty())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Data {
    pub next_id: u32,
    pub logins: Vec<Login>,
    /// Sites where the person chose "Never save".
    pub never: Vec<String>,
    pub addresses: Vec<Address>,
}

pub struct Vault {
    path: PathBuf,
    key: [u8; 32],
    pub data: Data,
}

pub fn file_path() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("rm-browser").join("vault.bin")
}

/// Is there a file of saved passwords yet? (Looking does not touch the keychain.)
pub fn exists() -> bool {
    file_path().exists()
}

/// Deletes the file of saved passwords (the key stays in the keychain and is used again by the next file).
pub fn reset() -> Result<(), String> {
    match fs::remove_file(file_path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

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
fn load_key(create: bool) -> Result<[u8; 32], String> {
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

fn seal(key: &[u8; 32], plain: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let mut nonce = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce);
    let sealed =
        cipher.encrypt(Nonce::from_slice(&nonce), plain).map_err(|_| "Could not encrypt the data.".to_string())?;
    Ok(passwords::frame(&nonce, &sealed))
}

fn unseal(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (nonce, sealed) = passwords::unframe(bytes)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher.decrypt(Nonce::from_slice(&nonce), sealed).map_err(|_| {
        "The saved passwords could not be opened: the key in the system keychain does not fit the file.".to_string()
    })
}

impl Vault {
    /// Opens the file (it needs the key from the keychain), or starts an empty one when there is no file yet.
    pub fn open() -> Result<Vault, String> {
        let path = file_path();
        match fs::read(&path) {
            Ok(bytes) => {
                let key = load_key(false)?;
                let plain = unseal(&key, &bytes)?;
                let mut data: Data =
                    serde_json::from_slice(&plain).map_err(|_| "The saved passwords file is damaged.".to_string())?;
                data.next_id = data.next_id.max(
                    data.logins.iter().map(|l| l.id).chain(data.addresses.iter().map(|a| a.id)).max().unwrap_or(0),
                );
                Ok(Vault { path, key, data })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let key = load_key(true)?;
                Ok(Vault { path, key, data: Data::default() })
            }
            Err(e) => Err(format!("The saved passwords file could not be read: {e}")),
        }
    }

    /// Writes the file: a new copy next to it first, then it takes the place of the old one.
    pub fn save(&self) -> Result<(), String> {
        let plain = serde_json::to_vec(&self.data).map_err(|e| e.to_string())?;
        let bytes = seal(&self.key, &plain)?;
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("bin.tmp");
        fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        self.data
            .logins
            .iter()
            .map(|l| Row { id: l.id, origin: &l.origin, user: &l.username, pass: &l.password })
            .collect()
    }

    fn next(&mut self) -> u32 {
        self.data.next_id += 1;
        self.data.next_id
    }

    pub fn login(&self, id: u32) -> Option<&Login> {
        self.data.logins.iter().find(|l| l.id == id)
    }

    /// Saves a login (the values are already cleaned). The same site and user name keeps one entry: its password is replaced.
    pub fn add_login(&mut self, origin: &str, user: &str, pass: &str, time: &str) -> Result<u32, String> {
        if let Some(l) = self.data.logins.iter_mut().find(|l| l.origin == origin && l.username == user) {
            l.password = pass.to_string();
            l.time = time.to_string();
            let id = l.id;
            self.save()?;
            return Ok(id);
        }
        if self.data.logins.len() >= MAX_LOGINS {
            return Err("There are too many saved passwords.".to_string());
        }
        let id = self.next();
        self.data.logins.push(Login {
            id,
            origin: origin.to_string(),
            username: user.to_string(),
            password: pass.to_string(),
            time: time.to_string(),
        });
        self.save()?;
        Ok(id)
    }

    /// Changes the user name and/or the password of a saved login.
    pub fn edit_login(&mut self, id: u32, user: &str, pass: Option<&str>, time: &str) -> Result<(), String> {
        let Some(origin) = self.login(id).map(|l| l.origin.clone()) else {
            return Err("That password is not saved any more.".to_string());
        };
        if self.data.logins.iter().any(|l| l.id != id && l.origin == origin && l.username == user) {
            return Err("A password for that user name is already saved for this site.".to_string());
        }
        if let Some(l) = self.data.logins.iter_mut().find(|l| l.id == id) {
            l.username = user.to_string();
            if let Some(p) = pass {
                l.password = p.to_string();
            }
            l.time = time.to_string();
        }
        self.save()
    }

    pub fn delete_login(&mut self, id: u32) -> Result<(), String> {
        self.data.logins.retain(|l| l.id != id);
        self.save()
    }

    pub fn add_never(&mut self, origin: &str) -> Result<(), String> {
        if !self.data.never.iter().any(|n| n == origin) {
            if self.data.never.len() >= MAX_NEVER {
                return Err("The list of sites that never save is full.".to_string());
            }
            self.data.never.push(origin.to_string());
        }
        self.save()
    }

    pub fn remove_never(&mut self, origin: &str) -> Result<(), String> {
        self.data.never.retain(|n| n != origin);
        self.save()
    }

    /// Adds an address (id 0) or replaces the one with that id.
    pub fn save_address(&mut self, id: u32, a: Address) -> Result<(), String> {
        let mut a = a.cleaned();
        if a.is_empty() {
            return Err("Fill in at least one part of the address.".to_string());
        }
        if id != 0 {
            let Some(slot) = self.data.addresses.iter_mut().find(|x| x.id == id) else {
                return Err("That address is not saved any more.".to_string());
            };
            a.id = id;
            *slot = a;
        } else {
            if self.data.addresses.len() >= MAX_ADDRESSES {
                return Err("There are too many saved addresses.".to_string());
            }
            a.id = self.next();
            self.data.addresses.push(a);
        }
        self.save()
    }

    pub fn delete_address(&mut self, id: u32) -> Result<(), String> {
        self.data.addresses.retain(|a| a.id != id);
        self.save()
    }
}
