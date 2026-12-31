//! The rules behind the list under the address bar (like Chrome's): sites from the bookmarks and history that match what was
//! typed, a completion for the box ("jugan" becomes "jugantor.com", with the added part selected), the line "search for what I
//! typed" and the search engine's own suggestions. The same rules the removed Java phone app had (Suggest.java, SuggestSource.java).
//! Only the standard library, so it can be tested on its own.

use std::collections::{HashMap, HashSet};

pub const SITE: u8 = 0;
pub const SEARCH: u8 = 1;
pub const RECENT: u8 = 2;

/// How many rows of each kind are shown (a site that is typed or completed comes first and is extra).
pub const MAX_NAV: usize = 3;
pub const MAX_NET: usize = 4;
/// How many recent searches the empty address bar lists.
pub const MAX_RECENT: usize = 8;
pub const MAX_TYPED: usize = 100;
/// A search longer than this is not listed again (it was probably a pasted text).
pub const MAX_RECENT_CHARS: usize = 120;
/// What is kept of an engine's answer.
pub const MAX_ANSWERS: usize = 8;
pub const MAX_LENGTH: usize = 100;

/// A page the person has been to or saved.
#[derive(Clone, Debug)]
pub struct Page {
    pub url: String,
    pub title: String,
    pub key: String,
    pub visits: u32,
    pub bookmark: bool,
    /// 0 = the newest history entry.
    pub age: i64,
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub kind: u8,
    /// What goes in the address bar when the row is picked with the arrow keys (a site without https://, or the words).
    pub text: String,
    /// A page's title (a site row only; may be empty).
    pub title: String,
    /// What is opened when the row is picked: for a site what the address bar takes, for a search the words.
    pub go: String,
    pub bookmark: bool,
}

impl Row {
    fn new(kind: u8, text: &str, title: &str, go: &str, bookmark: bool) -> Row {
        Row { kind, text: text.to_string(), title: title.to_string(), go: go.to_string(), bookmark }
    }

    /// True for a line that searches for words (typed, suggested by the engine or searched before), false for a site.
    pub fn searches(&self) -> bool {
        self.kind != SITE
    }
}

pub struct Built {
    pub rows: Vec<Row>,
    /// The whole text for the box with the completion added, or None when nothing is completed.
    pub inline: Option<String>,
}

// ------------------------------------------------------------ addresses

/// `s` without a leading `https://` or `http://` (any case).
fn without_scheme(s: &str) -> &str {
    for p in ["https://", "http://"] {
        if let Some(head) = s.get(..p.len()) {
            if head.eq_ignore_ascii_case(p) {
                return &s[p.len()..];
            }
        }
    }
    s
}

fn without_www(s: &str) -> &str {
    match s.get(..4) {
        Some(head) if head.eq_ignore_ascii_case("www.") => &s[4..],
        _ => s,
    }
}

/// What typed text is left once the front that does not matter (https://, www.) is taken off.
fn front(typed: &str) -> &str {
    without_www(without_scheme(typed))
}

/// An address the way it is shown and compared: no https://, no www., no #part, no closing slash.
pub fn strip(url: &str) -> String {
    let mut s = front(url.trim());
    if let Some(h) = s.find('#') {
        s = &s[..h];
    }
    s.trim_end_matches('/').to_string()
}

pub fn host_of(stripped: &str) -> &str {
    match stripped.find(['/', '?']) {
        Some(i) => &stripped[..i],
        None => stripped,
    }
}

fn cut_query(stripped: &str) -> &str {
    match stripped.find('?') {
        Some(q) => &stripped[..q],
        None => stripped,
    }
}

/// The test the address bar uses to tell an address from words to search for (plus about: pages).
pub fn looks_like_url(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    // ... and the path of a PDF file, which is opened and never searched for or sent to the search engine
    if t.starts_with("about:") || t.starts_with("http://") || t.starts_with("https://") || is_pdf_path(t) {
        return true;
    }
    !t.contains(' ') && t.contains('.') && !t.ends_with('.')
}

/// The text without the quotes around it, if it has them.
pub fn unquoted(t: &str) -> &str {
    t.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(t)
}

/// C:\\folder\\file.pdf, \\\\server\\share\\file.pdf, /home/me/file.pdf or file:///...
fn is_pdf_path(t: &str) -> bool {
    // Windows' "Copy as path" puts quotes around it
    let t = unquoted(t);
    let drive = matches!(t.get(1..3), Some(":\\" | ":/"));
    let full = t.starts_with('/') || t.starts_with("\\\\") || t.starts_with("file:") || drive;
    full && t.to_ascii_lowercase().ends_with(".pdf")
}

// ------------------------------------------------------------ the pages that can match

/// Bookmarks and history (newest first) as one list of distinct pages, both as (title, address). Only http and https pages,
/// never the browser's own.
pub fn pages<'a>(
    bookmarks: impl IntoIterator<Item = (&'a str, &'a str)>,
    history: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<Page> {
    let mut list: Vec<Page> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, (title, url)) in history.into_iter().enumerate() {
        if let Some(p) = add(&mut list, &mut index, url, title, i as i64) {
            list[p].visits += 1;
        }
    }
    for (title, url) in bookmarks {
        if let Some(p) = add(&mut list, &mut index, url, title, i64::from(i32::MAX / 2)) {
            list[p].bookmark = true;
        }
    }
    list
}

fn add(list: &mut Vec<Page>, index: &mut HashMap<String, usize>, url: &str, title: &str, age: i64) -> Option<usize> {
    let u = url.trim();
    let web = ["https://", "http://"].iter().any(|p| u.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)));
    if !web {
        return None;
    }
    let key = strip(u).to_lowercase();
    if key.is_empty() || host_of(&key).starts_with("app.localhost") {
        return None;
    }
    if let Some(&i) = index.get(&key) {
        let p = &mut list[i];
        if age < p.age {
            p.age = age;
        }
        if p.title.is_empty() && !title.is_empty() {
            p.title = title.to_string();
        }
        return Some(i);
    }
    list.push(Page { url: u.to_string(), title: title.to_string(), key: key.clone(), visits: 0, bookmark: false, age });
    index.insert(key, list.len() - 1);
    Some(list.len() - 1)
}

// ------------------------------------------------------------ matching

fn word_starts(text: &str, prefix: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = prefix.chars().collect();
    let n = t.len();
    let mut i = 0;
    while i < n {
        while i < n && !t[i].is_alphanumeric() {
            i += 1;
        }
        if i + p.len() <= n && t[i..i + p.len()] == p[..] {
            return true;
        }
        while i < n && t[i].is_alphanumeric() {
            i += 1;
        }
    }
    false
}

/// 0 = no match. A typed beginning of the address beats the beginning of the title, which beats a word further on.
fn score(p: &Page, qs: &str, words: &[String]) -> u32 {
    let path = cut_query(&p.key);
    let title = p.title.to_lowercase();
    if words.len() == 1 {
        let w = &words[0];
        if !qs.is_empty() && p.key.starts_with(qs) {
            return 100;
        }
        if title.starts_with(w.as_str()) {
            return 70;
        }
        if word_starts(&title, w) {
            return 50;
        }
        if word_starts(path, w) {
            return 40;
        }
        return 0;
    }
    for w in words {
        if !word_starts(&title, w) && !word_starts(path, w) {
            return 0;
        }
    }
    45
}

fn words(q: &str) -> Vec<String> {
    q.to_lowercase().split_whitespace().map(|s| s.to_string()).collect()
}

/// The pages that match what was typed, best first.
pub fn rank<'a>(typed: &str, pages: &'a [Page]) -> Vec<&'a Page> {
    let q = typed.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let qs = strip(&front(q).to_lowercase());
    let w = words(q);
    if w.len() == 1 && qs.is_empty() {
        return Vec::new(); // only "https://" or "www." so far
    }
    let mut scored: Vec<(u32, &Page)> = Vec::new();
    for p in pages {
        let s = score(p, &qs, &w);
        if s > 0 {
            scored.push((s, p));
        }
    }
    scored.sort_by(|(sa, a), (sb, b)| {
        sb.cmp(sa).then(b.bookmark.cmp(&a.bookmark)).then(b.visits.cmp(&a.visits)).then(a.age.cmp(&b.age))
    });
    scored.into_iter().map(|(_, p)| p).collect()
}

// ------------------------------------------------------------ completing the box

/// The typed text with a completion added ("jugan" gives "jugantor.com"), or None. A site's name is completed from the sites
/// visited most (bookmarks first); once a slash is typed, from the addresses of its pages. Nothing is completed for words
/// with a space.
pub fn inline(typed: &str, pages: &[Page]) -> Option<String> {
    if typed.is_empty() || typed.trim().len() != typed.len() || typed.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    let rem = front(typed).to_lowercase();
    if rem.is_empty() {
        return None;
    }
    if !rem.contains('/') && !rem.contains('?') {
        // host -> (bookmark, visits, newest age), in the order the hosts first appear
        let mut hosts: Vec<(&str, bool, u32, i64)> = Vec::new();
        let mut at: HashMap<&str, usize> = HashMap::new();
        for p in pages {
            let h = host_of(&p.key);
            let i = *at.entry(h).or_insert_with(|| {
                hosts.push((h, false, 0, i64::MAX));
                hosts.len() - 1
            });
            let v = &mut hosts[i];
            if p.bookmark {
                v.1 = true;
            }
            v.2 += p.visits;
            v.3 = v.3.min(p.age);
        }
        let mut best: Option<&(&str, bool, u32, i64)> = None;
        for e in &hosts {
            if !e.0.starts_with(rem.as_str()) || e.0.len() <= rem.len() {
                continue;
            }
            if best.map_or(true, |b| better(e, b)) {
                best = Some(e);
            }
        }
        return best.map(|b| format!("{}{}", typed, &b.0[rem.len()..]));
    }
    let mut best: Option<&Page> = None;
    for p in pages {
        if !p.key.starts_with(rem.as_str()) || p.key.len() <= rem.len() {
            continue;
        }
        let wins = match best {
            None => true,
            Some(b) => {
                (p.bookmark && !b.bookmark)
                    || (p.bookmark == b.bookmark && (p.visits > b.visits || (p.visits == b.visits && p.age < b.age)))
            }
        };
        if wins {
            best = Some(p);
        }
    }
    best.map(|b| format!("{}{}", typed, &b.key[rem.len()..]))
}

fn better(v: &(&str, bool, u32, i64), best: &(&str, bool, u32, i64)) -> bool {
    if v.1 != best.1 {
        return v.1;
    }
    if v.2 != best.2 {
        return v.2 > best.2;
    }
    if v.3 != best.3 {
        return v.3 < best.3;
    }
    v.0.len() < best.0.len()
}

// ------------------------------------------------------------ the list

/// The rows for what is typed. Order: the site that is typed or completed, matching pages, the line that searches for what was
/// typed, then the engine's suggestions (without repeats). `net` may be empty or stale; it is only the engine's part.
pub fn build(typed: &str, pages: &[Page], net: &[String], inline_ok: bool) -> Built {
    let mut rows: Vec<Row> = Vec::new();
    let q = typed.trim();
    if q.is_empty() {
        return Built { rows, inline: None };
    }
    let inl = if inline_ok { inline(typed, pages) } else { None };
    let mut first_key: Option<String> = None;
    if let Some(i) = &inl {
        let stripped = strip(i).to_lowercase();
        let host = host_of(&stripped).to_string();
        let mut best: Option<&Page> = None;
        for p in pages {
            if host_of(&p.key) != host {
                continue;
            }
            if best.map_or(true, |b| p.key.len() < b.key.len() && !b.bookmark) {
                best = Some(p);
            }
        }
        // the page of that exact address if there is one, else the shortest page of the site
        for p in pages {
            if p.key == stripped {
                best = Some(p);
            }
        }
        rows.push(Row::new(SITE, i, best.map_or("", |b| b.title.as_str()), i, best.is_some_and(|b| b.bookmark)));
        first_key = Some(stripped);
    } else if looks_like_url(q) {
        rows.push(Row::new(SITE, q, "", q, false));
        first_key = Some(strip(q).to_lowercase());
    }
    let mut n = 0;
    for p in rank(typed, pages) {
        if n >= MAX_NAV {
            break;
        }
        if first_key.as_deref() == Some(p.key.as_str()) {
            continue;
        }
        rows.push(Row::new(SITE, &strip(&p.url), &p.title, &p.url, p.bookmark));
        n += 1;
    }
    rows.push(Row::new(SEARCH, q, "", q, false));
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(q.to_lowercase());
    let mut m = 0;
    for s in net {
        if m >= MAX_NET {
            break;
        }
        let t = s.trim();
        if t.is_empty() || !seen.insert(t.to_lowercase()) {
            continue;
        }
        rows.push(Row::new(SEARCH, t, "", t, false));
        m += 1;
    }
    Built { rows, inline: inl }
}

// ------------------------------------------------------------ recent searches (the empty address bar)

/// What the person searched for before, newest first and without repeats, read from the addresses of the search result pages in
/// the history (Google, Bing, DuckDuckGo and Ecosia). Nothing is stored for this: private tabs leave no history, so they leave
/// no searches.
pub fn recent_searches<'a>(urls: impl IntoIterator<Item = &'a str>, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if max == 0 {
        return out;
    }
    for u in urls {
        if out.len() >= max {
            break;
        }
        if let Some(q) = search_of(u) {
            if seen.insert(q.to_lowercase()) {
                out.push(q);
            }
        }
    }
    out
}

/// The recent searches as the rows of the empty address bar (at most MAX_RECENT).
pub fn recent<'a>(urls: impl IntoIterator<Item = &'a str>) -> Built {
    let rows = recent_searches(urls, MAX_RECENT).iter().map(|q| Row::new(RECENT, q, "", q, false)).collect();
    Built { rows, inline: None }
}

fn google_host(h: &str) -> bool {
    let Some(tld) = h.strip_prefix("google.") else {
        return false;
    };
    let lower2 = |x: &str| x.len() == 2 && x.bytes().all(|c| c.is_ascii_lowercase());
    let parts: Vec<&str> = tld.split('.').collect();
    // google.com, google.de, google.co.uk, google.com.bd
    tld == "com"
        || (parts.len() == 1 && lower2(parts[0]))
        || (parts.len() == 2 && (parts[0] == "co" || parts[0] == "com") && lower2(parts[1]))
}

/// What `application/x-www-form-urlencoded` text says: `+` is a space, `%XX` is a byte; None for a broken `%` escape.
fn form_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = b.get(i + 1..i + 3)?;
                let h = std::str::from_utf8(hex).ok()?;
                if !hex.iter().all(|c| c.is_ascii_hexdigit()) {
                    return None;
                }
                out.push(u8::from_str_radix(h, 16).ok()?);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// The words searched for when this address is a search result page of one of the four engines, else None.
pub fn search_of(url: &str) -> Option<String> {
    let u = url.trim();
    let web = ["https://", "http://"].iter().any(|p| u.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)));
    if !web {
        return None;
    }
    let s = strip(u);
    let host_full = host_of(&s);
    let host = host_full.split(':').next().unwrap_or("").to_lowercase();
    let rest = &s[host_full.len()..];
    let qm = rest.find('?')?;
    let path = &rest[..qm];
    let query = &rest[qm + 1..];
    let ok = if google_host(&host) {
        path == "/search"
    } else if host == "bing.com" || host == "ecosia.org" {
        path == "/search"
    } else if host == "duckduckgo.com" {
        path.is_empty() || path == "/"
    } else {
        false
    };
    if !ok {
        return None;
    }
    for part in query.split('&') {
        let Some(v) = part.strip_prefix("q=") else {
            continue;
        };
        let v = form_decode(v)?; // a broken %-escape
        let cleaned: String = v.chars().map(|c| if c.is_whitespace() || c.is_control() { ' ' } else { c }).collect();
        let q = cleaned.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        return if q.is_empty() || q.encode_utf16().count() > MAX_RECENT_CHARS { None } else { Some(q) };
    }
    None
}

// ------------------------------------------------------------ what may leave the computer

const NEVER: [&str; 9] =
    ["about:", "javascript:", "data:", "file:", "view-source:", "content:", "intent:", "blob:", "ftp:"];

/// Whether what is typed may be sent to the search engine to get suggestions. Not with the switch off, not from a private tab,
/// not for an address, not for very long text and not for long runs of digits (a card number typed in the wrong place).
pub fn wants_network(typed: &str, private: bool, enabled: bool) -> bool {
    if !enabled || private {
        return false;
    }
    let q = typed.trim();
    if q.is_empty() || q.encode_utf16().count() > MAX_TYPED {
        return false;
    }
    if looks_like_url(q) || q.contains("://") || q.contains('/') || q.contains('@') {
        return false;
    }
    let l = q.to_lowercase();
    if NEVER.iter().any(|n| l.starts_with(n)) {
        return false;
    }
    q.chars().filter(|c| c.is_numeric()).count() < 12
}

// ------------------------------------------------------------ the engine's suggestions

const GOOGLE: &str = "https://suggestqueries.google.com/complete/search?";
const BING: &str = "https://api.bing.com/osjson.aspx?";
const ECOSIA: &str = "https://ac.ecosia.org/autocomplete?";
const DUCK: &str = "https://ac.duckduckgo.com/ac/?";

/// The text the way a form sends it: letters, digits and `.-*_` stay, a space is `+`, the rest is `%XX` of its UTF-8 bytes.
pub fn form_encode(s: &str) -> String {
    let mut o = String::with_capacity(s.len() * 3);
    for &b in s.as_bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => o.push(b as char),
            b' ' => o.push('+'),
            _ => o.push_str(&format!("%{:02X}", b)),
        }
    }
    o
}

/// The address to ask for this engine ("Google", "DuckDuckGo", "Bing", "Ecosia"; anything else is Google, like the search
/// itself), or None.
pub fn engine_url(engine: &str, typed: &str) -> Option<String> {
    let q = typed.trim();
    if q.is_empty() {
        return None;
    }
    let e = form_encode(q);
    Some(match engine {
        "Bing" => format!("{BING}query={e}"),
        "Ecosia" => format!("{ECOSIA}q={e}&type=list"),
        "DuckDuckGo" => format!("{DUCK}q={e}&type=list"),
        _ => format!("{GOOGLE}client=firefox&q={e}"),
    })
}

/// True only for the suggestion addresses above. The real fetcher checks this again before it connects.
pub fn allowed(url: &str) -> bool {
    [GOOGLE, BING, ECOSIA, DUCK].iter().any(|p| url.starts_with(p))
}

/// A JSON value, as far as the suggestion answer needs it.
#[derive(Debug)]
enum Json {
    List(Vec<Json>),
    Text(String),
    Other,
}

const MAX_DEPTH: usize = 32;

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            Some(())
        } else {
            None
        }
    }

    fn word(&mut self, w: &str) -> Option<Json> {
        if self.s[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Some(Json::Other)
        } else {
            None
        }
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.ws();
        match *self.s.get(self.i)? {
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(Json::List(v));
                }
                loop {
                    v.push(self.value(depth + 1)?);
                    self.ws();
                    match *self.s.get(self.i)? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(Json::List(v));
                        }
                        _ => return None,
                    }
                }
            }
            b'{' => {
                self.i += 1;
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(Json::Other);
                }
                loop {
                    self.ws();
                    self.text()?;
                    self.eat(b':')?;
                    self.value(depth + 1)?;
                    self.ws();
                    match *self.s.get(self.i)? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(Json::Other);
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => self.text().map(Json::Text),
            b't' => self.word("true"),
            b'f' => self.word("false"),
            b'n' => self.word("null"),
            b'-' | b'0'..=b'9' => {
                let from = self.i;
                while self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[from..self.i]).ok()?.parse::<f64>().ok()?;
                Some(Json::Other)
            }
            _ => None,
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
        if !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }

    fn text(&mut self) -> Option<String> {
        if self.s.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let hi = self.hex4()?;
                            if (0xD800..0xDC00).contains(&hi) && self.s[self.i..].starts_with(b"\\u") {
                                let save = self.i;
                                self.i += 2;
                                match self.hex4() {
                                    Some(lo) if (0xDC00..0xE000).contains(&lo) => {
                                        char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00))
                                            .unwrap_or('\u{fffd}')
                                    }
                                    _ => {
                                        self.i = save;
                                        '\u{fffd}'
                                    }
                                }
                            } else {
                                char::from_u32(hi).unwrap_or('\u{fffd}')
                            }
                        }
                        _ => return None,
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                c => out.push(c),
            }
        }
    }
}

fn read_json(body: &str) -> Option<Json> {
    let mut r = Reader { s: body.as_bytes(), i: 0 };
    let v = r.value(0)?;
    r.ws();
    if r.i == r.s.len() {
        Some(v)
    } else {
        None
    }
}

/// Reads an answer in the OpenSearch suggestion shape, ["what was typed", ["suggestion", ...], ...]. Anything else gives an
/// empty list. Suggestions are trimmed, not repeated, not the typed text itself, at most MAX_LENGTH characters, without control
/// characters.
pub fn parse(body: &str, typed: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(Json::List(top)) = read_json(body) else {
        return out;
    };
    let Some(Json::List(items)) = top.get(1) else {
        return out;
    };
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(typed.trim().to_lowercase());
    for o in items {
        if out.len() >= MAX_ANSWERS {
            break;
        }
        let Json::Text(s) = o else {
            continue;
        };
        let t = s.trim();
        if t.is_empty() || t.encode_utf16().count() > MAX_LENGTH || t.chars().any(|c| c.is_control()) {
            continue;
        }
        if seen.insert(t.to_lowercase()) {
            out.push(t.to_string());
        }
    }
    out
}

/// Asks the engine. Never fails: any failure is an empty list (the list then shows only what is on the computer).
pub fn fetch<F: Fn(&str) -> Result<String, String>>(get: F, engine: &str, typed: &str) -> Vec<String> {
    let Some(url) = engine_url(engine, typed) else {
        return Vec::new();
    };
    if !allowed(&url) {
        return Vec::new();
    }
    match get(&url) {
        Ok(body) => parse(&body, typed),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod pdf_path_tests {
    use super::{looks_like_url, wants_network};

    #[test]
    fn the_path_of_a_pdf_file_is_not_searched_for() {
        for path in [
            r"C:\Users\Me\My files\Note sheet.pdf",
            "/home/me/My files/a.PDF",
            "file:///C:/a%20b.pdf",
            "\"C:\\My files\\a.pdf\"",
        ] {
            assert!(looks_like_url(path), "{path}");
            assert!(!wants_network(path, false, true), "{path}");
        }
        assert!(!looks_like_url("how to make a .pdf"));
    }
}
