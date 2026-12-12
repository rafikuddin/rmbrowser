//! The rules of the password manager and of address autofill, kept apart from the files, the keychain and the web
//! views so they can be tested on their own: which web addresses may hold a login, what a saved entry may contain,
//! which saved logins belong to a page, and how the encrypted file is laid out. Nothing in here uses a crate.

pub const MAX_USER: usize = 200;
pub const MAX_PASS: usize = 512;
pub const MAX_FIELD: usize = 200;
pub const MAX_SITE: usize = 253;

/// Start of every message a web page sends to the browser about logins and addresses.
pub const WEB_PREFIX: &str = "rmpw:";

/// "https://example.com" for any page of that site. Logins belong to secure sites only (and to http://localhost, for
/// people who build websites). The path, the query, the fragment and any name:password@ are dropped, the host is
/// lower case and a port that is the usual one is dropped. Anything else gives None.
pub fn site_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return None;
    }
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let auth = &rest[..end];
    // The browser reads the host after the last @.
    let hostport = match auth.rfind('@') {
        Some(i) => &auth[i + 1..],
        None => auth,
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => {
            if p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n: u32 = p.parse().ok()?;
            if n == 0 || n > 65535 {
                return None;
            }
            (h, Some(n))
        }
        None => (hostport, None),
    };
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if !valid_host(&host) {
        return None;
    }
    let local = host == "localhost" || host == "127.0.0.1" || host.ends_with(".localhost");
    if scheme == "http" && !local {
        return None;
    }
    let default_port = if scheme == "https" { 443 } else { 80 };
    Some(match port {
        Some(p) if p != default_port => format!("{scheme}://{host}:{p}"),
        _ => format!("{scheme}://{host}"),
    })
}

fn valid_host(h: &str) -> bool {
    if h.is_empty() || h.len() > MAX_SITE {
        return false;
    }
    h.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// What a person typed in the "Site" box: "example.com" and "https://example.com/login" both give the site.
pub fn origin_from_input(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    if t.contains("://") {
        site_origin(t)
    } else {
        site_origin(&format!("https://{t}"))
    }
}

/// The part of an origin that is shown: "example.com", or "localhost:3000".
pub fn host_label(origin: &str) -> &str {
    origin.split_once("://").map(|x| x.1).unwrap_or(origin)
}

/// A user name: it may be empty (some sites ask only for a password) but has no control characters.
pub fn clean_username(s: &str) -> Option<String> {
    let t = s.trim();
    if t.chars().count() > MAX_USER || t.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(t.to_string())
}

/// A password is kept exactly as typed (spaces included). It has to have something in it.
pub fn clean_password(s: &str) -> Option<String> {
    if s.is_empty() || s.chars().count() > MAX_PASS || s.chars().any(|c| c == '\0' || c == '\r' || c == '\n') {
        return None;
    }
    Some(s.to_string())
}

/// One line of an address: no control characters, no spaces at the ends, cut at `max` characters.
pub fn clean_field(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(max).collect()
}

/// What the matching code needs to know about a saved login.
pub struct Row<'a> {
    pub id: u32,
    pub origin: &'a str,
    pub user: &'a str,
    pub pass: &'a str,
}

/// The logins that belong to a page: the same site, the same port, the same scheme. A subdomain is another site.
/// The list is in the order the user names are shown.
pub fn matches(rows: &[Row], origin: &str) -> Vec<u32> {
    let mut hit: Vec<&Row> = rows.iter().filter(|r| r.origin == origin).collect();
    hit.sort_by(|a, b| a.user.to_lowercase().cmp(&b.user.to_lowercase()).then(a.id.cmp(&b.id)));
    hit.iter().map(|r| r.id).collect()
}

#[derive(Debug, PartialEq)]
pub enum Save {
    /// Nothing like it is saved.
    New,
    /// The same site and user name are saved with another password.
    Update(u32),
    /// Already saved exactly like this.
    Same,
}

pub fn classify(rows: &[Row], origin: &str, user: &str, pass: &str) -> Save {
    match rows.iter().find(|r| r.origin == origin && r.user == user) {
        None => Save::New,
        Some(r) if r.pass == pass => Save::Same,
        Some(r) => Save::Update(r.id),
    }
}

/// Is a "save this password?" offer allowed for this page?
pub fn may_offer(private: bool, setting_on: bool, never: &[String], origin: &str) -> bool {
    !private && setting_on && !never.iter().any(|n| n == origin)
}

// ---------------------------------------------------------------- the encrypted file

/// First bytes of the vault file: what it is and which layout it has.
pub const MAGIC: &[u8; 4] = b"RMV1";
pub const NONCE_LEN: usize = 12;

/// magic + nonce + the encrypted data.
pub fn frame(nonce: &[u8; NONCE_LEN], sealed: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + sealed.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(nonce);
    out.extend_from_slice(sealed);
    out
}

/// Takes a vault file apart again: the nonce and the encrypted data.
pub fn unframe(bytes: &[u8]) -> Result<([u8; NONCE_LEN], &[u8]), String> {
    if bytes.len() < MAGIC.len() + NONCE_LEN + 16 || &bytes[..MAGIC.len()] != MAGIC {
        return Err("The saved passwords file is not in a format this version knows.".to_string());
    }
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&bytes[MAGIC.len()..MAGIC.len() + NONCE_LEN]);
    Ok((nonce, &bytes[MAGIC.len() + NONCE_LEN..]))
}

// ---------------------------------------------------------------- addresses

/// The parts of a saved address: key in the file, label on the page, longest text.
pub const ADDRESS_FIELDS: [(&str, &str, usize); 9] = [
    ("name", "Full name", 100),
    ("org", "Company", 100),
    ("street", "Street address", MAX_FIELD),
    ("city", "City", 100),
    ("state", "State or province", 100),
    ("postal", "Postal code", 30),
    ("country", "Country", 100),
    ("phone", "Phone", 40),
    ("email", "Email", 200),
];

/// One line to tell addresses apart in a list: the name and the street, or what there is.
pub fn address_line(name: &str, street: &str, city: &str, email: &str) -> String {
    let parts: Vec<&str> = [name, street, city, email].into_iter().filter(|s| !s.is_empty()).collect();
    parts.into_iter().take(2).collect::<Vec<_>>().join(", ")
}
