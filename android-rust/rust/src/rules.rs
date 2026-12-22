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

/// Turns what was typed into an address to load. Same rules as the desktop program.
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
    /// A private tab: its pages are not written to the history and the tab is not kept for the next start. (There is only
    /// one web view, so cookies and site data are shared with the other tabs.)
    pub private: bool,
    /// The tab group this tab is in; 0 is no group.
    pub group: u32,
    /// "Desktop site" is on for this tab (not kept for the next start).
    pub desktop: bool,
}

/// A group of tabs: a name (may be empty) and one of the nine colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub color: u8,
}

/// The nine group colours (Grey, Blue, Red, Yellow, Green, Pink, Purple, Cyan, Orange); the bar draws them.
pub const GROUP_COLORS: u8 = 9;
pub const MAX_GROUP_NAME: usize = 30;
pub const MAX_GROUPS: usize = 30;

/// A group name as it is kept: single spaces, no line breaks, at most 30 characters.
pub fn clean_group_name(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    one.chars().take(MAX_GROUP_NAME).collect::<String>().trim().to_string()
}

/// The largest scroll position that is believed (a page cannot be this long, but a message could claim it).
pub const MAX_SCROLL: u32 = 10_000_000;

/// The open tabs. The web view shows one of them; the others are only an address and a title until they are opened.
#[derive(Debug)]
pub struct Tabs {
    tabs: Vec<Tab>,
    groups: Vec<Group>,
    active: u32,
    next: u32,
    next_group: u32,
}

impl Tabs {
    fn empty() -> Tabs {
        Tabs { tabs: vec![], groups: vec![], active: 0, next: 1, next_group: 1 }
    }

    /// One tab with this address.
    pub fn new(first_url: &str) -> Tabs {
        let mut t = Tabs::empty();
        t.open(first_url);
        t
    }

    /// Opens the tabs of an earlier run. Anything that is not a loadable address or one of the browser's own pages is
    /// dropped; with nothing left, one new tab page.
    pub fn restore(urls: &[String], active: usize) -> Tabs {
        Tabs::restore_map(urls, active).0
    }

    /// Like `restore`, and also says which tab each address became (None for an address that was dropped).
    fn restore_map(urls: &[String], active: usize) -> (Tabs, Vec<Option<usize>>) {
        let mut t = Tabs::empty();
        let mut map = vec![None; urls.len()];
        let mut chosen = 0;
        for (i, u) in urls.iter().enumerate() {
            if !(loadable(u) || is_internal(u)) || t.tabs.len() >= MAX_TABS {
                continue;
            }
            if i == active {
                chosen = t.tabs.len();
            }
            map[i] = Some(t.tabs.len());
            t.push(u);
        }
        if t.tabs.is_empty() {
            t.push(&internal("newtab"));
        }
        t.active = t.tabs[chosen.min(t.tabs.len() - 1)].id;
        (t, map)
    }

    /// What `save_lines` wrote: the addresses, then "group:" lines, then "active:N" last. Lines that do not fit are
    /// ignored (the file may be damaged), so this never fails.
    pub fn restore_lines(lines: &[String]) -> Tabs {
        let mut urls: Vec<String> = vec![];
        let mut group_lines: Vec<&str> = vec![];
        let mut active = 0usize;
        for l in lines {
            if let Some(n) = l.strip_prefix("active:") {
                active = n.trim().parse::<usize>().unwrap_or(0);
            } else if l.starts_with("group:") {
                group_lines.push(l);
            } else {
                urls.push(l.clone());
            }
        }
        let (mut t, map) = Tabs::restore_map(&urls, active);
        for gl in group_lines {
            // group:<colour>:<tab numbers, comma separated>:<name>
            let mut parts = gl.splitn(4, ':');
            let _ = parts.next();
            let color = parts.next().and_then(|c| c.parse::<u8>().ok()).filter(|c| *c < GROUP_COLORS).unwrap_or(0);
            let idx: Vec<usize> = parts.next().unwrap_or("").split(',').filter_map(|n| n.trim().parse().ok()).collect();
            let name = clean_group_name(parts.next().unwrap_or(""));
            let members: Vec<usize> = idx
                .iter()
                .filter_map(|i| map.get(*i).copied().flatten())
                .filter(|n| t.tabs[*n].group == 0 && !t.tabs[*n].private)
                .collect();
            if members.is_empty() || t.groups.len() >= MAX_GROUPS {
                continue;
            }
            let id = t.next_group;
            t.next_group += 1;
            t.groups.push(Group { id, name, color });
            for n in members {
                t.tabs[n].group = id;
            }
        }
        t
    }

    fn push(&mut self, url: &str) -> u32 {
        let id = self.next;
        self.next += 1;
        self.tabs.push(Tab {
            id,
            url: url.to_string(),
            title: String::new(),
            scroll: 0,
            private: false,
            group: 0,
            desktop: false,
        });
        id
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn list(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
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

    /// Opens a tab right after the active one (after its whole group, when it is in one) and makes it the active one.
    /// None when there are too many tabs.
    pub fn open(&mut self, url: &str) -> Option<u32> {
        self.insert(url, false)
    }

    /// Like `open`, for a private tab.
    pub fn open_private(&mut self, url: &str) -> Option<u32> {
        self.insert(url, true)
    }

    fn insert(&mut self, url: &str, private: bool) -> Option<u32> {
        if self.tabs.len() >= MAX_TABS {
            return None;
        }
        let id = self.next;
        self.next += 1;
        let at = match self.index(self.active) {
            Some(i) => {
                let g = self.tabs[i].group;
                let mut end = i;
                if g != 0 {
                    while end + 1 < self.tabs.len() && self.tabs[end + 1].group == g {
                        end += 1;
                    }
                }
                end + 1
            }
            None => self.tabs.len(),
        };
        self.tabs.insert(
            at,
            Tab { id, url: url.to_string(), title: String::new(), scroll: 0, private, group: 0, desktop: false },
        );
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
        self.prune_groups();
        Some(self.active)
    }

    /// Closes every tab but one new tab page.
    pub fn close_all(&mut self) -> u32 {
        self.tabs.clear();
        self.groups.clear();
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

    pub fn set_desktop(&mut self, id: u32, on: bool) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.desktop = on;
        }
    }

    // ------------------------------------------------------------ tab groups

    /// Groups that have no tab left are dropped.
    fn prune_groups(&mut self) {
        let tabs = &self.tabs;
        self.groups.retain(|g| tabs.iter().any(|t| t.group == g.id));
    }

    /// Moves the tab at `from` so that it sits right after the last other tab of `group` (it stays where it is when no
    /// other tab is in that group). Used for adding a tab to a group and for taking one out (it follows its old group, so
    /// that group is not split in two).
    fn move_next_to(&mut self, from: usize, group: u32) {
        let tab = self.tabs.remove(from);
        let at = match self.tabs.iter().rposition(|t| t.group == group) {
            Some(last) if group != 0 => last + 1,
            _ => from.min(self.tabs.len()),
        };
        self.tabs.insert(at, tab);
    }

    /// Puts a tab in a new group. None for a private tab, a tab that is not there, or too many groups.
    pub fn new_group(&mut self, tab: u32, name: &str, color: u8) -> Option<u32> {
        let i = self.index(tab)?;
        if self.tabs[i].private || self.groups.len() >= MAX_GROUPS {
            return None;
        }
        let old = self.tabs[i].group;
        let id = self.next_group;
        self.next_group += 1;
        self.groups.push(Group {
            id,
            name: clean_group_name(name),
            color: if color < GROUP_COLORS { color } else { 0 },
        });
        self.tabs[i].group = id;
        if old != 0 {
            self.move_next_to(i, old);
        }
        self.prune_groups();
        Some(id)
    }

    /// Puts a tab in an existing group. False for a private tab, or a tab or group that is not there.
    pub fn add_to_group(&mut self, tab: u32, group: u32) -> bool {
        let i = match self.index(tab) {
            Some(i) => i,
            None => return false,
        };
        if self.tabs[i].private || !self.groups.iter().any(|g| g.id == group) {
            return false;
        }
        let old = self.tabs[i].group;
        if old == group {
            return true;
        }
        self.tabs[i].group = group;
        self.move_next_to(i, group);
        self.prune_groups();
        true
    }

    /// Takes a tab out of its group. False when it was in none.
    pub fn remove_from_group(&mut self, tab: u32) -> bool {
        let i = match self.index(tab) {
            Some(i) => i,
            None => return false,
        };
        let old = self.tabs[i].group;
        if old == 0 {
            return false;
        }
        self.tabs[i].group = 0;
        // the tab goes after the last tab of the group it left, so the group stays in one piece
        let tab = self.tabs.remove(i);
        let at = match self.tabs.iter().rposition(|t| t.group == old) {
            Some(last) => last + 1,
            None => i.min(self.tabs.len()),
        };
        self.tabs.insert(at, tab);
        self.prune_groups();
        true
    }

    /// Renames a group and/or gives it another colour. False when there is no such group.
    pub fn edit_group(&mut self, group: u32, name: Option<&str>, color: Option<u8>) -> bool {
        match self.groups.iter_mut().find(|g| g.id == group) {
            Some(g) => {
                if let Some(n) = name {
                    g.name = clean_group_name(n);
                }
                if let Some(c) = color {
                    if c < GROUP_COLORS {
                        g.color = c;
                    }
                }
                true
            }
            None => false,
        }
    }

    /// Dissolves a group: its tabs stay where they are, in no group.
    pub fn ungroup(&mut self, group: u32) -> bool {
        let before = self.groups.len();
        self.groups.retain(|g| g.id != group);
        for t in self.tabs.iter_mut().filter(|t| t.group == group) {
            t.group = 0;
        }
        self.groups.len() != before
    }

    // ------------------------------------------------------------ keeping

    /// The addresses of all tabs and the position of the active one, for the next start.
    pub fn snapshot(&self) -> (Vec<String>, usize) {
        let urls = self.tabs.iter().map(|t| t.url.clone()).collect();
        (urls, self.index(self.active).unwrap_or(0))
    }

    /// What is kept for the next start: the addresses of the tabs that are not private, one "group:" line for each tab
    /// group, and "active:N" last. When the active tab is private, the next tab that is not (or the last one) is the
    /// active one next time.
    pub fn save_lines(&self) -> Vec<String> {
        let kept: Vec<&Tab> = self.tabs.iter().filter(|t| !t.private).collect();
        let mut out: Vec<String> = kept.iter().map(|t| t.url.clone()).collect();
        for g in &self.groups {
            let idx: Vec<String> =
                kept.iter().enumerate().filter(|(_, t)| t.group == g.id).map(|(i, _)| i.to_string()).collect();
            if !idx.is_empty() {
                out.push(format!("group:{}:{}:{}", g.color, idx.join(","), g.name));
            }
        }
        let at = self.index(self.active).unwrap_or(0);
        let active = if kept.is_empty() {
            0
        } else if self.tabs[at].private {
            // the number, among the tabs that are kept, of the first one after the active tab (else the last one)
            let before = self.tabs[..at].iter().filter(|t| !t.private).count();
            before.min(kept.len() - 1)
        } else {
            self.tabs[..at].iter().filter(|t| !t.private).count()
        };
        out.push(format!("active:{active}"));
        out
    }

    /// What the bar and the tab list on the page need.
    pub fn json(&self) -> String {
        let mut s = format!("{{\"active\":{},\"tabs\":[", self.active);
        for (i, t) in self.tabs.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"id\":{},\"url\":{},\"title\":{},\"p\":{},\"g\":{}}}",
                t.id,
                json_string(&t.url),
                json_string(&t.title),
                t.private,
                t.group
            ));
        }
        s.push_str("],\"groups\":[");
        for (i, g) in self.groups.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{{\"id\":{},\"name\":{},\"color\":{}}}", g.id, json_string(&g.name), g.color));
        }
        s.push_str("]}");
        s
    }
}

// ---------------------------------------------------------------- page translation by Google's address rewriting

/// The pages of Google's translation service live at <the site's name with - for . and -- for ->.translate.goog.
pub const TRANSLATE_SUFFIX: &str = ".translate.goog";

/// The parts of a web address: (scheme, host, everything from the first "/", "?" or "#" on). The host is lower case.
fn split_url(url: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some((scheme.to_ascii_lowercase(), rest[..end].to_ascii_lowercase(), rest[end..].to_string()))
}

/// A language tag as Google's address wants it ("bn", "zh-CN"): letters and "-", 2 to 8 long.
fn plain_tag(t: &str) -> bool {
    (2..=8).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') && !t.starts_with('-')
}

/// The address of the same page in Google's translation service, translated into `target` (`ui` is the language of the
/// service's own words). None when the page cannot be sent there: not a web address, a site with a port, a login in
/// the address, an address that is a number or has no dot, a site name that is not plain ASCII, a name too long for one
/// label, or a page that is already one of Google's translated ones (use `original_of` first).
pub fn translate_url(url: &str, target: &str, ui: &str) -> Option<String> {
    let (scheme, host, tail) = split_url(url)?;
    if scheme != "https" && scheme != "http" {
        return None;
    }
    if !plain_tag(target) || !plain_tag(ui) {
        return None;
    }
    let plain = !host.is_empty()
        && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    if !plain
        || !host.contains('.')
        || host.starts_with(['.', '-'])
        || host.ends_with(['.', '-'])
        || host.contains("..")
    {
        return None;
    }
    if host.ends_with(TRANSLATE_SUFFIX) || host.split('.').any(|l| l.starts_with("xn--")) {
        return None;
    }
    if host.split('.').all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit())) {
        return None; // 192.168.0.1
    }
    let label = host.replace('-', "--").replace('.', "-");
    if label.len() > 63 {
        return None;
    }
    let (before_frag, frag) = match tail.find('#') {
        Some(i) => (&tail[..i], &tail[i..]),
        None => (&tail[..], ""),
    };
    let (path, query) = match before_frag.find('?') {
        Some(i) => (&before_frag[..i], &before_frag[i + 1..]),
        None => (before_frag, ""),
    };
    let mut params: Vec<String> =
        query.split('&').filter(|p| !p.is_empty() && !p.starts_with("_x_tr_")).map(|p| p.to_string()).collect();
    params.push("_x_tr_sl=auto".to_string());
    params.push(format!("_x_tr_tl={target}"));
    params.push(format!("_x_tr_hl={ui}"));
    params.push("_x_tr_pto=wapp".to_string());
    let path = if path.is_empty() { "/" } else { path };
    Some(format!("https://{label}{TRANSLATE_SUFFIX}{path}?{}{frag}", params.join("&")))
}

/// The page that a Google translation address shows, or None when this is not one (or it uses the name encodings that
/// are only needed for names that are not plain ASCII).
pub fn original_of(url: &str) -> Option<String> {
    let (scheme, host, tail) = split_url(url)?;
    if scheme != "https" {
        return None;
    }
    let label = host.strip_suffix(TRANSLATE_SUFFIX)?;
    if label.is_empty() || label.contains('.') {
        return None;
    }
    let mut name = String::new();
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '-' {
            if chars.peek() == Some(&'-') {
                chars.next();
                name.push('-');
            } else {
                name.push('.');
            }
        } else {
            name.push(c);
        }
    }
    if name.is_empty() || name.starts_with(['.', '-']) || name.ends_with(['.', '-']) || name.contains("..") {
        return None;
    }
    let (before_frag, frag) = match tail.find('#') {
        Some(i) => (&tail[..i], &tail[i..]),
        None => (&tail[..], ""),
    };
    let (path, query) = match before_frag.find('?') {
        Some(i) => (&before_frag[..i], &before_frag[i + 1..]),
        None => (before_frag, ""),
    };
    if query.split('&').any(|p| p.starts_with("_x_tr_enc=") || p.starts_with("_x_tr_hp=")) {
        return None;
    }
    let kept: Vec<&str> = query.split('&').filter(|p| !p.is_empty() && !p.starts_with("_x_tr_")).collect();
    let q = if kept.is_empty() { String::new() } else { format!("?{}", kept.join("&")) };
    Some(format!("https://{name}{path}{q}{frag}"))
}
