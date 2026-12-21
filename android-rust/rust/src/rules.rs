//! The rules of the Rust phone app that need nothing from Android: addresses and the list of tabs.
//! Only `std` is used here, so they are checked with plain `rustc` (see `phonecore-test.rs`).

/// Where the browser's own pages live. The custom protocol "app" is served at this address on Android.
pub const ORIGIN: &str = "http://app.localhost";

/// The browser's own pages.
pub const ROUTES: [&str; 10] =
    ["newtab", "settings", "history", "bookmarks", "downloads", "help", "welcome", "private", "passwords", "addresses"];

/// More tabs than this are refused (each one is only an address and a title, but the list is shown on one screen).
pub const MAX_TABS: usize = 99;

/// True for the browser's own pages. The address must be exactly this origin: "http://app.localhost.example.com" is
/// somebody else's site and is not one of them.
pub fn is_internal(url: &str) -> bool {
    match url.strip_prefix(ORIGIN) {
        Some(rest) => rest.is_empty() || rest.starts_with(['/', '?', '#']),
        None => false,
    }
}

fn known(route: &str) -> bool {
    ROUTES.contains(&route)
}

/// The first part of the path of an internal address: "settings" for http://app.localhost/settings#backup.
/// Empty for any other address; "newtab" for the bare origin.
pub fn route(url: &str) -> String {
    if !is_internal(url) {
        return String::new();
    }
    let rest = &url[ORIGIN.len()..];
    let rest = rest.strip_prefix('/').unwrap_or("");
    let end = rest.find(['/', '#', '?']).unwrap_or(rest.len());
    let r = &rest[..end];
    if r.is_empty() {
        "newtab".to_string()
    } else {
        r.to_string()
    }
}

/// "settings#backup" (from about:settings#backup) to the real address. Unknown pages become the new tab page.
pub fn internal(page: &str) -> String {
    let (mut p, mut hash) = match page.find('#') {
        Some(i) => (page[..i].to_string(), page[i..].to_string()),
        None => (page.to_string(), String::new()),
    };
    if let Some(q) = p.find('?') {
        p.truncate(q);
    }
    p = p.replace('/', "");
    // about:extensions is the Extensions section of the settings page
    if p == "extensions" {
        p = "settings".into();
        hash = "#extensions".into();
    }
    if !known(&p) {
        p = "newtab".into();
        hash.clear();
    }
    format!("{ORIGIN}/{p}{hash}")
}

/// What the address bar shows: nothing on the new tab page, about:settings for the settings page.
pub fn display(url: &str) -> String {
    if !is_internal(url) {
        return url.to_string();
    }
    let r = route(url);
    if r == "newtab" || r == "private" {
        String::new()
    } else {
        format!("about:{r}")
    }
}

/// The part of an address between the scheme and the first "/", "?" or "#" (port included), lower case.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest[..end].to_ascii_lowercase()
}

/// Like the "application/x-www-form-urlencoded" encoding of a query: a space is "+", letters, digits and "*-._" stay.
pub fn form_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The address of a search for these words with the chosen engine, whatever the words look like.
pub fn search_url(text: &str, engine: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let base = match engine {
        "Bing" => "https://www.bing.com/search?q=",
        "Ecosia" => "https://www.ecosia.org/search?q=",
        "DuckDuckGo" => "https://duckduckgo.com/?q=",
        _ => "https://www.google.com/search?q=",
    };
    Some(format!("{base}{}", form_encode(t)))
}

/// Turns what was typed into an address to load. Same rules as the desktop program and the Java app.
pub fn resolve(text: &str, engine: &str, https_only: bool) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(p) = t.strip_prefix("about:") {
        // the private tab's start page belongs to private tabs only
        let p = if p.replace('/', "").starts_with("private") { "newtab" } else { p };
        return Some(internal(p));
    }
    if let Some(rest) = t.strip_prefix("http://") {
        let local = rest.starts_with("localhost") || rest.starts_with("127.0.0.1");
        if https_only && !local {
            return Some(format!("https://{rest}"));
        }
        return Some(t.to_string());
    }
    if t.starts_with("https://") {
        return Some(t.to_string());
    }
    if !t.contains(' ') && t.contains('.') && !t.ends_with('.') {
        return Some(format!("https://{t}"));
    }
    search_url(t, engine)
}

/// What the web view may be sent to: the browser's own pages and web addresses. Anything else (file:, content:,
/// intent:, javascript:, data: ...) is not loaded.
pub fn loadable(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    l.starts_with("https://") || l.starts_with("http://")
}

/// "%E0%A6%AC+x" to "ব x". None for a broken %-escape or bytes that are not UTF-8.
pub fn form_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = s.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

fn google_host(h: &str) -> bool {
    let Some(tld) = h.strip_prefix("google.") else { return false };
    let is_two_letters = |x: &str| x.len() == 2 && x.bytes().all(|c| c.is_ascii_lowercase());
    // google.com, google.de, google.co.uk, google.com.bd
    tld == "com"
        || is_two_letters(tld)
        || tld.split_once('.').map(|(a, b)| (a == "co" || a == "com") && is_two_letters(b)).unwrap_or(false)
}

/// Searches longer than this are not listed again (they were probably a pasted text).
pub const MAX_SEARCH_CHARS: usize = 120;

/// The words searched for when this address is a search result page of Google (any country), Bing, DuckDuckGo or
/// Ecosia, else None.
pub fn search_of(url: &str) -> Option<String> {
    let u = url.trim();
    let l = u.to_ascii_lowercase();
    let rest = if l.starts_with("https://") {
        &u[8..]
    } else if l.starts_with("http://") {
        &u[7..]
    } else {
        return None;
    };
    let rest = rest.split('#').next().unwrap_or("");
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let mut host = rest[..end].to_ascii_lowercase();
    if let Some(i) = host.find(':') {
        host.truncate(i);
    }
    if let Some(h) = host.strip_prefix("www.") {
        host = h.to_string();
    }
    let after = &rest[end..];
    let (path, query) = after.split_once('?')?;
    let ok = if google_host(&host) || host == "bing.com" || host == "ecosia.org" {
        path == "/search"
    } else if host == "duckduckgo.com" {
        path.is_empty() || path == "/"
    } else {
        false
    };
    if !ok {
        return None;
    }
    let part = query.split('&').find_map(|p| p.strip_prefix("q="))?;
    let v = form_decode(part)?;
    let words = v
        .chars()
        .map(|c| if c.is_whitespace() || c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if words.is_empty() || words.chars().count() > MAX_SEARCH_CHARS {
        None
    } else {
        Some(words)
    }
}

/// What was searched for before, newest first (the addresses are given newest first), without repeats (capital
/// letters ignored), at most `max`.
pub fn recent_searches<'a>(urls: impl Iterator<Item = &'a str>, max: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for u in urls {
        if out.len() >= max {
            break;
        }
        if let Some(q) = search_of(u) {
            let key = q.to_lowercase();
            if !out.iter().any(|o| o.to_lowercase() == key) {
                out.push(q);
            }
        }
    }
    out
}

/// A string for JSON, safe to put into a script: quotes, backslashes, control characters, line separators and
/// "<" (so that "</script>" can never end a script early) are escaped.
pub fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub id: u32,
    pub url: String,
    pub title: String,
    /// How far down the page was when the person left this tab (the page is loaded again when the tab is opened, and
    /// scrolled back to here).
    pub scroll: u32,
}

/// The largest scroll position that is believed (a page cannot be this long, but a message could claim it).
pub const MAX_SCROLL: u32 = 10_000_000;

/// The open tabs. The web view shows one of them; the others are only an address and a title until they are opened.
#[derive(Debug)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: u32,
    next: u32,
}

impl Tabs {
    /// One tab with this address.
    pub fn new(first_url: &str) -> Tabs {
        let mut t = Tabs { tabs: vec![], active: 0, next: 1 };
        t.open(first_url);
        t
    }

    /// Opens the tabs of an earlier run. Anything that is not a loadable address or one of the browser's own pages is
    /// dropped; with nothing left, one new tab page.
    pub fn restore(urls: &[String], active: usize) -> Tabs {
        let mut t = Tabs { tabs: vec![], active: 0, next: 1 };
        let mut chosen = 0;
        for (i, u) in urls.iter().enumerate() {
            if !(loadable(u) || is_internal(u)) || t.tabs.len() >= MAX_TABS {
                continue;
            }
            if i == active {
                chosen = t.tabs.len();
            }
            t.push(u);
        }
        if t.tabs.is_empty() {
            t.push(&internal("newtab"));
        }
        t.active = t.tabs[chosen.min(t.tabs.len() - 1)].id;
        t
    }

    fn push(&mut self, url: &str) -> u32 {
        let id = self.next;
        self.next += 1;
        self.tabs.push(Tab { id, url: url.to_string(), title: String::new(), scroll: 0 });
        id
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn list(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active_id(&self) -> u32 {
        self.active
    }

    pub fn active(&self) -> &Tab {
        self.tabs.iter().find(|t| t.id == self.active).unwrap_or(&self.tabs[0])
    }

    pub fn get(&self, id: u32) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn index(&self, id: u32) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// Opens a tab right after the active one and makes it the active one. None when there are too many tabs.
    pub fn open(&mut self, url: &str) -> Option<u32> {
        if self.tabs.len() >= MAX_TABS {
            return None;
        }
        let id = self.next;
        self.next += 1;
        let at = self.index(self.active).map(|i| i + 1).unwrap_or(self.tabs.len());
        self.tabs.insert(at, Tab { id, url: url.to_string(), title: String::new(), scroll: 0 });
        self.active = id;
        Some(id)
    }

    /// Makes a tab the active one. False when there is no such tab.
    pub fn activate(&mut self, id: u32) -> bool {
        if self.index(id).is_some() {
            self.active = id;
            true
        } else {
            false
        }
    }

    /// Closes a tab. When it was the active one, the tab that followed it (or the last one) becomes active; closing
    /// the only tab leaves one new tab page. Returns the id of the active tab afterwards, or None when there was no
    /// such tab.
    pub fn close(&mut self, id: u32) -> Option<u32> {
        let i = self.index(id)?;
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            let n = self.push(&internal("newtab"));
            self.active = n;
        } else if self.active == id {
            self.active = self.tabs[i.min(self.tabs.len() - 1)].id;
        }
        Some(self.active)
    }

    /// Closes every tab but one new tab page.
    pub fn close_all(&mut self) -> u32 {
        self.tabs.clear();
        let n = self.push(&internal("newtab"));
        self.active = n;
        n
    }

    pub fn set_url(&mut self, id: u32, url: &str) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            if t.url != url {
                t.url = url.to_string();
                // the old title and the place in it belong to the old page
                t.title.clear();
                t.scroll = 0;
            }
        }
    }

    pub fn set_scroll(&mut self, id: u32, y: u32) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.scroll = y.min(MAX_SCROLL);
        }
    }

    pub fn set_title(&mut self, id: u32, title: &str) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.title = title.chars().take(200).collect();
        }
    }

    /// The addresses of all tabs and the position of the active one, for the next start.
    pub fn snapshot(&self) -> (Vec<String>, usize) {
        let urls = self.tabs.iter().map(|t| t.url.clone()).collect();
        (urls, self.index(self.active).unwrap_or(0))
    }

    /// What the bar and the tab list on the page need.
    pub fn json(&self) -> String {
        let mut s = format!("{{\"active\":{},\"tabs\":[", self.active);
        for (i, t) in self.tabs.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"id\":{},\"url\":{},\"title\":{}}}",
                t.id,
                json_string(&t.url),
                json_string(&t.title)
            ));
        }
        s.push_str("]}");
        s
    }
}
