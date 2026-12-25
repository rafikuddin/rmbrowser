//! The saved passwords and addresses. They live in one file, `vault.bin` in the browser's data folder, encrypted with
//! ChaCha20-Poly1305. The key is 32 random bytes kept in the system keychain (Windows Credential Manager, macOS
//! Keychain, the Linux secret service), never next to the file. The file layout is in passwords.rs.
//!
//! This file never leaves the device. A cloud backup holds the passwords only if the person turns that on, and then
//! locked with a backup password (secrets.rs).

// Where the key comes from differs: `vault_key.rs` is the system keychain on computers, and the phone app has its own
// (a key kept by the Android Keystore).
use crate::passwords::{self, Row, NONCE_LEN};
use crate::vault_key;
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

    fn parts(&self) -> [&str; 9] {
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
    }

    pub fn is_empty(&self) -> bool {
        self.parts().iter().all(|s| s.is_empty())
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
    /// Set while passwords are part of the cloud backup (secrets.rs). It is in this file, so it is encrypted too.
    pub backup_lock: Option<crate::secrets::Lock>,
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

pub fn seal(key: &[u8; 32], plain: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let mut nonce = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce);
    let sealed =
        cipher.encrypt(Nonce::from_slice(&nonce), plain).map_err(|_| "Could not encrypt the data.".to_string())?;
    Ok(passwords::frame(&nonce, &sealed))
}

pub fn unseal(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (nonce, sealed) = passwords::unframe(bytes)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher.decrypt(Nonce::from_slice(&nonce), sealed).map_err(|_| vault_key::WRONG_KEY.to_string())
}

impl Vault {
    /// Opens the file (it needs the key from the keychain), or starts an empty one when there is no file yet.
    pub fn open() -> Result<Vault, String> {
        Vault::open_at(file_path())
    }

    /// The same for a file at another place (the phone app keeps the place it started with).
    pub fn open_at(path: PathBuf) -> Result<Vault, String> {
        match fs::read(&path) {
            Ok(bytes) => {
                let key = vault_key::load(false)?;
                let plain = unseal(&key, &bytes)?;
                let mut data: Data =
                    serde_json::from_slice(&plain).map_err(|_| "The saved passwords file is damaged.".to_string())?;
                data.next_id = data.next_id.max(
                    data.logins.iter().map(|l| l.id).chain(data.addresses.iter().map(|a| a.id)).max().unwrap_or(0),
                );
                Ok(Vault { path, key, data })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let key = vault_key::load(true)?;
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

    /// Adds what a backup holds. Nothing that is saved here is changed or removed: a login that is already saved for a
    /// site and user name keeps its password. Returns how many logins and addresses were added.
    pub fn merge(
        &mut self,
        logins: Vec<Login>,
        never: Vec<String>,
        addresses: Vec<Address>,
    ) -> Result<(usize, usize), String> {
        let (mut new_logins, mut new_addresses) = (0, 0);
        for mut l in logins {
            // the same rules as for something typed in
            let (Some(origin), Some(user), Some(pass)) = (
                passwords::site_origin(&l.origin),
                passwords::clean_username(&l.username),
                passwords::clean_password(&l.password),
            ) else {
                continue;
            };
            if self.data.logins.len() >= MAX_LOGINS
                || self.data.logins.iter().any(|x| x.origin == origin && x.username == user)
            {
                continue;
            }
            l.id = self.next();
            (l.origin, l.username, l.password) = (origin, user, pass);
            l.time = passwords::clean_field(&l.time, 60);
            self.data.logins.push(l);
            new_logins += 1;
        }
        for site in never {
            let Some(origin) = passwords::site_origin(&site) else { continue };
            if self.data.never.len() < MAX_NEVER && !self.data.never.contains(&origin) {
                self.data.never.push(origin);
            }
        }
        for a in addresses {
            let mut a = a.cleaned();
            let same = |x: &Address| Address { id: 0, ..x.clone() }.parts() == Address { id: 0, ..a.clone() }.parts();
            if a.is_empty() || self.data.addresses.len() >= MAX_ADDRESSES || self.data.addresses.iter().any(same) {
                continue;
            }
            a.id = self.next();
            self.data.addresses.push(a);
            new_addresses += 1;
        }
        self.save()?;
        Ok((new_logins, new_addresses))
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
