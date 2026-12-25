//! Saved passwords and addresses inside a cloud backup. They are locked with a backup password that only the person
//! knows: Argon2id makes a key from it and ChaCha20-Poly1305 seals them with that key, so whoever can read the
//! backup file (OneDrive, or someone in the Microsoft account) cannot read them without it.
//!
//! The backup password itself is never kept. What is kept, inside the encrypted vault file, is the `Lock`: the salt
//! and the key made from it, so that later backups do not have to ask again. Restoring on another install asks.

use crate::vault::{self, Address, Data, Login};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use rand::RngCore;
use serde::{Deserialize, Serialize};

pub const MIN_CHARS: usize = 8;
const MAX_CHARS: usize = 200;

pub const WRONG_PASSWORD: &str = "That backup password is not right.";
pub const NOT_SET: &str =
    "Set a backup password again (Backup and Sync, Passwords and autofill), or turn that switch off.";
const DAMAGED: &str = "The saved passwords in this backup are damaged.";

/// Cost of making the key: memory in KiB, passes, lanes. Written into each backup, so it can be raised later.
#[cfg(not(test))]
const COST: (u32, u32, u32) = (64 * 1024, 3, 1);
#[cfg(test)]
const COST: (u32, u32, u32) = (8 * 1024, 1, 1);

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Lock {
    salt: String,
    key: String,
    m: u32,
    t: u32,
    p: u32,
}

impl std::fmt::Debug for Lock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lock(..)")
    }
}

/// The part of a backup file that holds them.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Sealed {
    pub v: u32,
    pub m: u32,
    pub t: u32,
    pub p: u32,
    pub salt: String,
    pub data: String,
}

/// What is inside, once opened.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Secrets {
    pub logins: Vec<Login>,
    pub never: Vec<String>,
    pub addresses: Vec<Address>,
}

fn derive(password: &str, salt: &[u8], (m, t, p): (u32, u32, u32)) -> Result<[u8; 32], String> {
    let params = Params::new(m, t, p, Some(32)).map_err(|_| DAMAGED.to_string())?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|_| "This device could not make the key for the backup password.".to_string())?;
    Ok(key)
}

/// A new lock for a password the person has just chosen.
pub fn lock_from(password: &str) -> Result<Lock, String> {
    let n = password.chars().count();
    if n < MIN_CHARS {
        return Err(format!("Use at least {MIN_CHARS} characters."));
    }
    if n > MAX_CHARS {
        return Err("That password is too long.".to_string());
    }
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let key = derive(password, &salt, COST)?;
    Ok(Lock { salt: STANDARD.encode(salt), key: STANDARD.encode(key), m: COST.0, t: COST.1, p: COST.2 })
}

/// Whether there is anything to put in a backup.
pub fn anything(data: &Data) -> bool {
    !(data.logins.is_empty() && data.never.is_empty() && data.addresses.is_empty())
}

/// Seals the saved passwords and addresses for a backup.
pub fn seal(lock: &Lock, data: &Data) -> Result<Sealed, String> {
    let key: [u8; 32] =
        STANDARD.decode(&lock.key).ok().and_then(|k| k.try_into().ok()).ok_or_else(|| NOT_SET.to_string())?;
    let secrets = Secrets { logins: data.logins.clone(), never: data.never.clone(), addresses: data.addresses.clone() };
    let plain = serde_json::to_vec(&secrets).map_err(|e| e.to_string())?;
    Ok(Sealed {
        v: 1,
        m: lock.m,
        t: lock.t,
        p: lock.p,
        salt: lock.salt.clone(),
        data: STANDARD.encode(vault::seal(&key, &plain)?),
    })
}

/// Opens what a backup holds. The file may have been changed by someone else, so the cost it asks for is bounded.
pub fn open(password: &str, s: &Sealed) -> Result<Secrets, String> {
    if s.v != 1 {
        return Err("This backup was made by a newer RM Browser. Update this one first.".to_string());
    }
    if !(8 * 1024..=128 * 1024).contains(&s.m) || !(1..=6).contains(&s.t) || !(1..=4).contains(&s.p) {
        return Err(DAMAGED.to_string());
    }
    let salt = STANDARD.decode(&s.salt).map_err(|_| DAMAGED.to_string())?;
    let bytes = STANDARD.decode(&s.data).map_err(|_| DAMAGED.to_string())?;
    if password.chars().count() > MAX_CHARS {
        return Err(WRONG_PASSWORD.to_string());
    }
    let key = derive(password, &salt, (s.m, s.t, s.p))?;
    let plain = vault::unseal(&key, &bytes).map_err(|_| WRONG_PASSWORD.to_string())?;
    serde_json::from_slice(&plain).map_err(|_| DAMAGED.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data {
            logins: vec![Login {
                id: 1,
                origin: "https://example.com".into(),
                username: "rafik".into(),
                password: "s3cret-word".into(),
                time: "today".into(),
            }],
            never: vec!["https://never.example".into()],
            addresses: vec![Address { id: 2, city: "Dhaka".into(), ..Address::default() }],
            ..Data::default()
        }
    }

    #[test]
    fn only_the_backup_password_opens_it() {
        let lock = lock_from("correct horse").unwrap();
        let sealed = seal(&lock, &data()).unwrap();
        let file = serde_json::to_string(&sealed).unwrap();
        for hidden in ["s3cret-word", "rafik", "example.com", "Dhaka", "correct horse"] {
            assert!(!file.contains(hidden), "{hidden} can be read in the file");
        }
        let got = open("correct horse", &sealed).unwrap();
        assert_eq!(got.logins[0].password, "s3cret-word");
        assert_eq!(got.never, data().never);
        assert_eq!(got.addresses[0].city, "Dhaka");
        assert_eq!(open("correct horsf", &sealed).err().unwrap(), WRONG_PASSWORD);
        assert_eq!(open("", &sealed).err().unwrap(), WRONG_PASSWORD);
    }

    #[test]
    fn short_passwords_and_costly_or_damaged_files_are_refused() {
        assert!(lock_from("1234567").is_err());
        let lock = lock_from("12345678").unwrap();
        let good = seal(&lock, &data()).unwrap();
        let bad = |f: &dyn Fn(&mut Sealed)| {
            let mut s = good.clone();
            f(&mut s);
            open("12345678", &s).is_err()
        };
        assert!(bad(&|s| s.m = u32::MAX));
        assert!(bad(&|s| s.t = 1000));
        assert!(bad(&|s| s.p = 0));
        assert!(bad(&|s| s.v = 2));
        assert!(bad(&|s| s.data = "not base64!".into()));
        assert!(bad(&|s| s.data = STANDARD.encode([1u8; 5])));
        assert!(!bad(&|_| {}));
    }
}
