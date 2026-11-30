//! rmbrowser: a tiny text-mode web browser in one dependency-free Rust file.
//!
//!     rustc --edition 2021 -O rmbrowser.rs
//!     ./rmbrowser example.com            # interactive
//!     ./rmbrowser --dump example.com     # render once and print (pipe into `less -R`)
//!
//! Pipeline: URL -> HTTP/1.1 over a TcpStream -> HTML tokenizer -> text layout -> terminal.
//! The standard library has no TLS, so https:// pages are fetched by shelling out to `curl`.
//! No JavaScript, CSS, images or forms: think `lynx`, not Chrome. Needs Rust 1.70+.

use std::env;
use std::fmt;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::Duration;

const UA: &str = "rmbrowser/0.1 (text-mode browser written in Rust)";
const MAX_BODY: u64 = 16 * 1024 * 1024;
const HELP: &str = "  <number>   follow a link on the page     g <url>   open a URL, host or file
  b / f      back / forward                r         reload
  l          list this page's links        q         quit";

// ───────────────────────────── URLs ─────────────────────────────

#[derive(Clone, Debug, PartialEq)]
struct Url {
    scheme: String, // "http", "https" or "file"
    host: String,
    port: u16,
    path: String, // starts with '/', keeps the ?query, never has a #fragment
}

impl Url {
    fn parse(input: &str) -> Result<Url, String> {
        let input = input.trim();
        if input.chars().any(|c| c.is_control()) {
            return Err("URL contains control characters".to_string());
        }
        let (scheme, rest) = match input.split_once("://") {
            Some(parts) => parts,
            None => return Err(format!("not an absolute URL: {input}")),
        };
        let scheme = scheme.to_ascii_lowercase();
        let rest = rest.split('#').next().unwrap_or("");
        if scheme == "file" {
            return Ok(Url { scheme, host: String::new(), port: 0, path: rest.to_string() });
        }
        let default_port: u16 = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            other => return Err(format!("unsupported scheme: {other}")),
        };
        let cut = rest.find(|c: char| c == '/' || c == '?').unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(cut);
        let authority = authority.rsplit('@').next().unwrap_or(authority); // drop user:pass@
        let mut host = authority;
        let mut port = default_port;
        if let Some(i) = authority.rfind(':') {
            if !authority[i..].contains(']') {
                host = &authority[..i];
                port = match authority[i + 1..].parse::<u16>() {
                    Ok(p) => p,
                    Err(_) => return Err(format!("bad port in {input}")),
                };
            }
        }
        if host.is_empty() {
            return Err(format!("missing host in {input}"));
        }
        let path = if tail.starts_with('/') { tail.to_string() } else { format!("/{tail}") };
        Ok(Url { scheme, host: host.to_ascii_lowercase(), port, path })
    }

    fn host_header(&self) -> String {
        let default = if self.scheme == "https" { 443 } else { 80 };
        if self.port == default {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// Resolve `href` (found on this page) into an absolute URL, if it is one we can open.
    fn join(&self, href: &str) -> Option<Url> {
        let href = href.trim().split('#').next().unwrap_or("");
        if href.chars().any(|c| c.is_control()) {
            return None;
        }
        if href.is_empty() {
            return Some(self.clone()); // "#section": same page
        }
        if has_scheme(href) {
            return Url::parse(href).ok(); // mailto:, javascript:, ftp: ... fail here
        }
        if let Some(rest) = href.strip_prefix("//") {
            return Url::parse(&format!("{}://{}", self.scheme, rest)).ok();
        }
        let base = self.path.split('?').next().unwrap_or("/");
        let dir = match base.rfind('/') {
            Some(i) => &base[..=i],
            None => "",
        };
        let joined = if href.starts_with('/') {
            href.to_string()
        } else if href.starts_with('?') {
            format!("{base}{href}")
        } else {
            format!("{dir}{href}")
        };
        let mut url = self.clone();
        url.path = normalize(&joined);
        Some(url)
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.scheme == "file" {
            write!(f, "file://{}", self.path)
        } else {
            write!(f, "{}://{}{}", self.scheme, self.host_header(), self.path)
        }
    }
}

fn has_scheme(s: &str) -> bool {
    match s.find(':') {
        Some(i) if i > 0 => {
            s.as_bytes()[0].is_ascii_alphabetic()
                && s[..i].chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
        }
        _ => false,
    }
}

/// Collapse "." and ".." segments, leaving any ?query alone.
fn normalize(path_and_query: &str) -> String {
    let cut = path_and_query.find('?').unwrap_or(path_and_query.len());
    let (path, query) = path_and_query.split_at(cut);
    let mut segs: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            _ => segs.push(seg),
        }
    }
    let mut out = format!("/{}", segs.join("/"));
    let dir_like = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    if dir_like && !segs.is_empty() {
        out.push('/');
    }
    out.push_str(query);
    out
}

// ─────────────────────── Fetching (HTTP/1.1 on std) ───────────────────────

struct Response {
    status: u16,
    content_type: String,
    body: Vec<u8>,
    url: Url,                 // where we ended up
    location: Option<String>, // Location header, for redirects
}

fn fetch(start: &Url) -> Result<Response, String> {
    let mut url = start.clone();
    for _ in 0..10 {
        let mut resp = match url.scheme.as_str() {
            "http" => fetch_http(&url)?,
            "file" => fetch_file(&url)?,
            _ => fetch_curl(&url)?,
        };
        let is_redirect = matches!(resp.status, 301 | 302 | 303 | 307 | 308);
        if let (true, Some(loc)) = (is_redirect, resp.location.take()) {
            let next = match url.join(&loc) {
                Some(next) => next,
                None => return Err(format!("bad redirect to {loc}")),
            };
            if next.scheme == "file" && start.scheme != "file" {
                return Err("refusing to redirect from the web to a local file".to_string());
            }
            url = next;
            continue;
        }
        return Ok(resp);
    }
    Err("too many redirects".to_string())
}

fn fetch_file(url: &Url) -> Result<Response, String> {
    let body = fs::read(&url.path).map_err(|e| format!("{}: {e}", url.path))?;
    let is_html = url.path.ends_with(".html") || url.path.ends_with(".htm");
    let content_type = if is_html { "text/html" } else { "text/plain" };
    Ok(Response {
        status: 200,
        content_type: content_type.to_string(),
        body,
        url: url.clone(),
        location: None,
    })
}

fn fetch_http(url: &Url) -> Result<Response, String> {
    let host = url.host.trim_start_matches('[').trim_end_matches(']');
    let addr = match (host, url.port).to_socket_addrs() {
        Ok(mut addrs) => match addrs.next() {
            Some(a) => a,
            None => return Err(format!("no address found for {host}")),
        },
        Err(e) => return Err(format!("can't resolve {host}: {e}")),
    };
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(10))
        .map_err(|e| format!("can't connect to {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {UA}\r\nAccept: text/html, text/plain;q=0.9, */*;q=0.5\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        url.path.replace(' ', "%20"),
        url.host_header(),
    );
    stream.write_all(request.as_bytes()).map_err(|e| format!("send failed: {e}"))?;

    // "Connection: close" means the server hangs up when it's done, so read to EOF.
    let mut raw = Vec::new();
    let result = (&mut stream).take(MAX_BODY).read_to_end(&mut raw);
    if raw.is_empty() {
        return Err(match result {
            Err(e) => format!("read failed: {e}"),
            Ok(_) => "server closed the connection without replying".to_string(),
        });
    }
    parse_response(&raw, url)
}

fn parse_response(raw: &[u8], url: &Url) -> Result<Response, String> {
    let split = match find(raw, b"\r\n\r\n") {
        Some(i) => i,
        None => return Err("malformed reply from server".to_string()),
    };
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let mut lines = head.lines();
    let status: u16 = match lines.next().and_then(|l| l.split_whitespace().nth(1)) {
        Some(code) => match code.parse::<u16>() {
            Ok(n) => n,
            Err(_) => return Err("malformed status line".to_string()),
        },
        None => return Err("malformed status line".to_string()),
    };
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let header = |name: &str| -> Option<String> {
        headers.iter().find(|h| h.0 == name).map(|h| h.1.clone())
    };

    let mut body = raw[split + 4..].to_vec();
    let chunked = header("transfer-encoding").map_or(false, |v| v.to_ascii_lowercase().contains("chunked"));
    if chunked {
        body = dechunk(&body);
    } else if let Some(n) = header("content-length").and_then(|v| v.parse::<usize>().ok()) {
        body.truncate(n);
    }
    if let Some(enc) = header("content-encoding") {
        if !enc.eq_ignore_ascii_case("identity") {
            return Err(format!("server sent a {enc}-compressed page, which this browser can't decode"));
        }
    }
    Ok(Response {
        status,
        content_type: header("content-type").unwrap_or_default(),
        body,
        url: url.clone(),
        location: header("location"),
    })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Undo "Transfer-Encoding: chunked": repeated `<hex size>\r\n<data>\r\n`, ended by a 0 chunk.
fn dechunk(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(eol) = find(data, b"\r\n") {
        let size_line = String::from_utf8_lossy(&data[..eol]).to_string();
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let size = match usize::from_str_radix(size_hex, 16) {
            Ok(n) => n,
            Err(_) => break,
        };
        data = &data[eol + 2..];
        if size == 0 {
            break;
        }
        let take = size.min(data.len());
        out.extend_from_slice(&data[..take]);
        if data.len() < size.saturating_add(2) {
            break;
        }
        data = &data[size + 2..];
    }
    out
}

/// https:// goes through the system `curl`, because std has no TLS.
fn fetch_curl(url: &Url) -> Result<Response, String> {
    let output = Command::new("curl")
        .args(["-sS", "-L", "--max-redirs", "10", "--max-time", "30", "--compressed"])
        .args(["--proto", "=http,https", "--proto-redir", "=http,https", "-A", UA])
        .args(["-w", "\n%{http_code}\n%{content_type}\n%{url_effective}"])
        .arg(url.to_string())
        .output()
        .map_err(|e| format!("https:// pages need `curl` on your PATH ({e})"))?;
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    // curl prints our -w template after the body, so peel it off the end.
    let mut parts = output.stdout.rsplitn(4, |b| *b == b'\n');
    let empty: &[u8] = &[];
    let effective = parts.next().unwrap_or(empty);
    let content_type = parts.next().unwrap_or(empty);
    let code = parts.next().unwrap_or(empty);
    let body = parts.next().unwrap_or(empty);

    let status: u16 = String::from_utf8_lossy(code).trim().parse::<u16>().unwrap_or(0);
    if status == 0 {
        return Err(if stderr.is_empty() { "request failed".to_string() } else { stderr });
    }
    let mut body = body.to_vec();
    body.truncate(MAX_BODY as usize);
    let final_url = String::from_utf8_lossy(effective).trim().to_string();
    Ok(Response {
        status,
        content_type: String::from_utf8_lossy(content_type).trim().to_string(),
        body,
        url: Url::parse(&final_url).unwrap_or_else(|_| url.clone()),
        location: None,
    })
}

// ───────────────────────── Text decoding ─────────────────────────

/// Drop control characters so a page can't smuggle terminal escape codes. Keeps \n \t \r.
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t' || *c == '\r').collect()
}

fn charset_of(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let after = lower.split("charset=").nth(1)?;
    let value: String = after
        .trim_start_matches(|c: char| c == '"' || c == '\'' || c == ' ')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// Bytes -> String. Understands UTF-8 (the default) and Latin-1, from the header or a <meta> tag.
fn decode(body: &[u8], content_type: &str) -> String {
    let charset = charset_of(content_type).or_else(|| {
        let head = String::from_utf8_lossy(&body[..body.len().min(2048)]).to_string();
        charset_of(&head)
    });
    let latin1 = match charset.as_deref() {
        Some("iso-8859-1") | Some("latin1") | Some("windows-1252") | Some("us-ascii") => true,
        _ => false,
    };
    if latin1 {
        body.iter().map(|&b| b as char).collect()
    } else {
        String::from_utf8_lossy(body).to_string()
    }
}

fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "bull" => '•',
        "middot" => '·',
        "laquo" => '«',
        "raquo" => '»',
        "times" => '×',
        "euro" => '€',
        "pound" => '£',
        "yen" => '¥',
        "cent" => '¢',
        "deg" => '°',
        "para" => '¶',
        "sect" => '§',
        "larr" => '←',
        "rarr" => '→',
        "uarr" => '↑',
        "darr" => '↓',
        "eacute" => 'é',
        "egrave" => 'è',
        "agrave" => 'à',
        "uuml" => 'ü',
        "ouml" => 'ö',
        "auml" => 'ä',
        "ntilde" => 'ñ',
        "ccedil" => 'ç',
        _ => return None,
    })
}

/// Decode &amp; &#65; &#x41; style references (unknown ones are left as they were).
fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let semi = rest.char_indices().take(12).find(|&(_, c)| c == ';').map(|(i, _)| i);
        let mut decoded: Option<(char, usize)> = None;
        if let Some(end) = semi {
            let name = &rest[..end];
            let ch = if let Some(num) = name.strip_prefix('#') {
                let code = match num.strip_prefix(|c: char| c == 'x' || c == 'X') {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => num.parse::<u32>().ok(),
                };
                code.and_then(char::from_u32)
            } else {
                named_entity(name)
            };
            if let Some(c) = ch {
                decoded = Some((c, end + 1));
            }
        }
        match decoded {
            Some((c, used)) => {
                out.push(c);
                rest = &rest[used..];
            }
            None => out.push('&'),
        }
    }
    out.push_str(rest);
    clean(&out)
}

// ───────────────────────── HTML tokenizer ─────────────────────────

enum Tok {
    Text(String),
    Open(String, Vec<(String, String)>, bool), // tag, attributes, self-closing?
    Close(String),
}

fn tokenize(html: &str) -> Vec<Tok> {
    let bytes = html.as_bytes();
    let lower = html.to_ascii_lowercase(); // same byte offsets as `html`
    let mut toks = Vec::new();
    let mut i = 0;
    let mut text_from = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let next = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
        let after = if i + 2 < bytes.len() { bytes[i + 2] } else { 0 };
        let is_open = next.is_ascii_alphabetic();
        let is_close = next == b'/' && after.is_ascii_alphabetic();
        let is_decl = next == b'!' || next == b'?';
        if !(is_open || is_close || is_decl) {
            i += 1; // a lone '<' is just text
            continue;
        }
        if text_from < i {
            toks.push(Tok::Text(decode_entities(&html[text_from..i])));
        }
        if is_decl {
            // <!DOCTYPE ...>, <?xml ...?> and <!-- comments -->
            let (skip, end) = if html[i..].starts_with("<!--") { (4, "-->") } else { (2, ">") };
            i = match html[i + skip..].find(end) {
                Some(p) => i + skip + p + end.len(),
                None => bytes.len(),
            };
        } else if is_close {
            let name: String = html[i + 2..]
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '>' && *c != '/')
                .collect();
            toks.push(Tok::Close(name.to_ascii_lowercase()));
            i = match html[i..].find('>') {
                Some(p) => i + p + 1,
                None => bytes.len(),
            };
        } else {
            let (name, attrs, self_closing, end) = parse_tag(html, i + 1);
            i = end;
            let raw_text = (name == "script" || name == "style") && !self_closing;
            toks.push(Tok::Open(name.clone(), attrs, self_closing));
            if raw_text {
                // Everything up to the matching close tag is code, not content.
                i = match lower[i..].find(&format!("</{name}")) {
                    Some(p) => i + p,
                    None => bytes.len(),
                };
            }
        }
        text_from = i;
    }
    if text_from < bytes.len() {
        toks.push(Tok::Text(decode_entities(&html[text_from..])));
    }
    toks
}

/// Parse `name attr="v" ...>` starting just after the '<'. Returns (name, attrs, self_closing, end).
fn parse_tag(html: &str, start: usize) -> (String, Vec<(String, String)>, bool, usize) {
    let b = html.as_bytes();
    let mut i = start;
    while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' && b[i] != b'/' {
        i += 1;
    }
    let name = html[start..i].to_ascii_lowercase();
    let mut attrs = Vec::new();
    let mut self_closing = false;
    loop {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        if b[i] == b'>' {
            i += 1;
            break;
        }
        if b[i] == b'/' {
            if i + 1 < b.len() && b[i + 1] == b'>' {
                self_closing = true;
            }
            i += 1;
            continue;
        }
        let key_start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        if i == key_start {
            i += 1; // stray '=' or similar: skip it
            continue;
        }
        let key = html[key_start..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let quote = b[i];
                i += 1;
                let value_start = i;
                while i < b.len() && b[i] != quote {
                    i += 1;
                }
                value = decode_entities(&html[value_start..i]);
                i += 1; // the closing quote
            } else {
                let value_start = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                value = decode_entities(&html[value_start..i]);
            }
        }
        attrs.push((key, value));
    }
    (name, attrs, self_closing, i.min(b.len()))
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs.iter().find(|a| a.0 == key).map(|a| a.1.as_str())
}

// ───────────────────── Text layout (word wrap, lists, links) ─────────────────────

const BOLD: u8 = 1;
const DIM: u8 = 2;
const ITALIC: u8 = 4;
const UNDER: u8 = 8;
const STRIKE: u8 = 16;
const LINK: u8 = 32;

/// Accumulates wrapped output. Words go in via `word`/`text`; block elements call `block`.
struct Out {
    done: String,           // finished lines
    line: String,           // the line being built (may contain ANSI codes)
    width: usize,           // wrap column
    indent: usize,          // left margin for new lines (blockquotes, lists)
    col: usize,             // visible columns used on `line`
    dirty: bool,            // `line` has content
    at_start: bool,         // no word yet on this line (a bullet may be there)
    space: bool,            // whitespace seen since the last word
    blank: bool,            // a blank line is owed before the next content
    bullet: Option<String>, // "• " or "3. ", drawn when the item's first content arrives
    color: bool,
}

impl Out {
    fn new(width: usize, color: bool) -> Out {
        Out {
            done: String::new(),
            line: String::new(),
            width,
            indent: 0,
            col: 0,
            dirty: false,
            at_start: true,
            space: false,
            blank: false,
            bullet: None,
            color,
        }
    }

    /// End the current line (if it has anything on it).
    fn flush_line(&mut self) {
        if self.dirty {
            self.done.push_str(self.line.trim_end());
            self.done.push('\n');
        }
        self.line.clear();
        self.col = 0;
        self.dirty = false;
        self.at_start = true;
    }

    /// End the current line and ask for a blank line before whatever comes next.
    fn block(&mut self) {
        self.flush_line();
        self.blank = true;
    }

    /// Prepare a fresh line: owed blank line, left margin, pending list bullet.
    fn begin_line(&mut self) {
        if self.dirty {
            return;
        }
        if self.blank {
            if !self.done.is_empty() && !self.done.ends_with("\n\n") {
                self.done.push('\n');
            }
            self.blank = false;
        }
        let (pad, bullet) = match self.bullet.take() {
            Some(b) => (self.indent.saturating_sub(b.chars().count()), b),
            None => (self.indent, String::new()),
        };
        self.line = " ".repeat(pad) + &bullet;
        self.col = pad + bullet.chars().count();
        self.dirty = true;
        self.at_start = true;
    }

    /// Append text to the line, wrapped in ANSI style codes when colour is on.
    fn put(&mut self, s: &str, style: u8) {
        let mut codes: Vec<&str> = Vec::new();
        if self.color {
            if style & BOLD != 0 {
                codes.push("1");
            }
            if style & DIM != 0 {
                codes.push("2");
            }
            if style & ITALIC != 0 {
                codes.push("3");
            }
            if style & UNDER != 0 {
                codes.push("4");
            }
            if style & STRIKE != 0 {
                codes.push("9");
            }
            if style & LINK != 0 {
                codes.push("36");
            }
        }
        if codes.is_empty() {
            self.line.push_str(s);
        } else {
            self.line.push_str(&format!("\x1b[{}m{}\x1b[0m", codes.join(";"), s));
        }
        self.col += s.chars().count();
        self.at_start = false;
    }

    /// One word. A space goes before it only if whitespace was seen (so `<b>a</b>b` stays "ab").
    fn word(&mut self, w: &str, style: u8) {
        self.begin_line();
        let n = w.chars().count();
        if !self.at_start && self.space {
            if self.col + 1 + n > self.width {
                self.flush_line();
                self.begin_line();
            } else {
                self.line.push(' ');
                self.col += 1;
            }
        }
        self.put(w, style);
        self.space = false;
    }

    /// A run of ordinary text: collapse whitespace, wrap at word boundaries.
    fn text(&mut self, s: &str, style: u8) {
        if s.starts_with(|c: char| c.is_ascii_whitespace()) {
            self.space = true;
        }
        let mut first = true;
        for w in s.split_ascii_whitespace() {
            if !first {
                self.space = true;
            }
            first = false;
            self.word(w, style);
        }
        if s.ends_with(|c: char| c.is_ascii_whitespace()) {
            self.space = true;
        }
    }

    /// Preformatted text: keep every newline and space, never wrap.
    fn pre(&mut self, s: &str, style: u8) {
        for (i, seg) in s.split('\n').enumerate() {
            if i > 0 {
                if self.dirty {
                    self.flush_line();
                } else if !self.done.is_empty() {
                    self.done.push('\n'); // a blank line inside the block
                }
            }
            let seg = seg.trim_end_matches('\r').replace('\t', "    ");
            if !seg.is_empty() {
                self.begin_line();
                self.put(&seg, style);
            }
        }
        self.space = false;
    }

    /// <br>: end the line, or leave a blank one if the line is already empty.
    fn br(&mut self) {
        if self.dirty {
            self.flush_line();
        } else if !self.done.is_empty() && !self.done.ends_with("\n\n") {
            self.done.push('\n');
        }
    }

    /// A separator such as the "|" between table cells.
    fn sep(&mut self, s: &str, style: u8) {
        self.space = true;
        self.word(s, style);
        self.space = true;
    }

    fn finish(mut self) -> String {
        self.flush_line();
        self.done.trim_end().to_string()
    }
}

struct Page {
    title: String,
    text: String,
    links: Vec<Url>, // link N on the page is links[N - 1]
}

fn render_html(html: &str, base: &Url, width: usize, color: bool) -> Page {
    let mut o = Out::new(width, color);
    let mut links: Vec<Url> = Vec::new();
    let mut title = String::new();
    let mut skip: Option<(String, usize)> = None; // inside <script>, <svg>, ... (tag, nesting)
    let mut lists: Vec<(bool, usize)> = Vec::new(); // (ordered?, items so far)
    let mut link: Option<usize> = None; // number of the link we're inside
    let mut in_title = false;
    let mut in_pre = false;
    let mut pre_first = false;
    let mut cell = 0;
    let mut bold = 0u32;
    let mut ital = 0u32;
    let mut under = 0u32;
    let mut strike = 0u32;

    for tok in tokenize(html) {
        match tok {
            Tok::Text(t) => {
                if in_title {
                    title.push_str(&t);
                    continue;
                }
                if skip.is_some() {
                    continue;
                }
                let mut style: u8 = 0;
                if bold > 0 {
                    style |= BOLD;
                }
                if ital > 0 {
                    style |= ITALIC;
                }
                if under > 0 {
                    style |= UNDER;
                }
                if strike > 0 {
                    style |= STRIKE;
                }
                if link.is_some() {
                    style |= LINK | UNDER;
                }
                if in_pre {
                    // A newline right after <pre> is not part of the content.
                    let t = if pre_first { t.strip_prefix('\n').unwrap_or(t.as_str()) } else { t.as_str() };
                    pre_first = false;
                    o.pre(t, style);
                } else {
                    o.text(&t, style);
                }
            }

            Tok::Open(name, attrs, self_closing) => {
                let n = name.as_str();
                if n == "title" {
                    in_title = !self_closing;
                    continue;
                }
                if let Some((sk, depth)) = skip.as_mut() {
                    if sk.as_str() == n {
                        *depth += 1;
                    }
                    continue;
                }
                match n {
                    "script" | "style" | "noscript" | "template" | "svg" | "iframe" | "object"
                    | "canvas" | "select" | "textarea" => {
                        if !self_closing {
                            skip = Some((name.clone(), 1));
                        }
                    }
                    "br" => o.br(),
                    "hr" => {
                        o.block();
                        let n = o.width.saturating_sub(o.indent).min(60);
                        o.begin_line();
                        o.put(&"─".repeat(n), DIM);
                        o.block();
                    }
                    "p" | "table" | "dl" | "figure" | "address" | "details" | "fieldset" => o.block(),
                    "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "aside"
                    | "center" | "form" | "summary" | "figcaption" | "caption" | "dt" | "dd" | "body" => {
                        o.flush_line()
                    }
                    "tr" => {
                        o.flush_line();
                        cell = 0;
                    }
                    "td" | "th" => {
                        if cell > 0 {
                            o.sep("|", DIM);
                        }
                        cell += 1;
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        o.block();
                        bold += 1;
                        let level = (n.as_bytes()[1] - b'0') as usize;
                        o.word(&"#".repeat(level), BOLD);
                        o.space = true;
                    }
                    "blockquote" => {
                        o.block();
                        o.indent += 4;
                    }
                    "pre" => {
                        o.block();
                        in_pre = true;
                        pre_first = true;
                    }
                    "ul" | "ol" => {
                        if lists.is_empty() {
                            o.block();
                        } else {
                            o.flush_line();
                        }
                        lists.push((n == "ol", 0));
                        o.indent += if n == "ol" { 4 } else { 2 };
                    }
                    "li" => {
                        o.flush_line();
                        let bullet = match lists.last_mut() {
                            Some((true, count)) => {
                                *count += 1;
                                format!("{count}. ")
                            }
                            _ => "• ".to_string(),
                        };
                        o.bullet = Some(bullet);
                    }
                    "a" => {
                        if let Some(u) = attr(&attrs, "href").and_then(|h| base.join(h)) {
                            links.push(u);
                            link = Some(links.len());
                        }
                    }
                    "b" | "strong" => bold += 1,
                    "i" | "em" | "cite" | "var" | "dfn" => ital += 1,
                    "u" | "ins" => under += 1,
                    "s" | "strike" | "del" => strike += 1,
                    "img" => match attr(&attrs, "alt").map(str::trim) {
                        Some("") => {} // decorative image
                        Some(alt) => o.word(&format!("[{alt}]"), DIM),
                        None => o.word("[image]", DIM),
                    },
                    _ => {}
                }
            }

            Tok::Close(name) => {
                let n = name.as_str();
                if n == "title" {
                    in_title = false;
                    continue;
                }
                let mut finished = false;
                if let Some((sk, depth)) = skip.as_mut() {
                    if sk.as_str() == n {
                        *depth -= 1;
                        finished = *depth == 0;
                    }
                }
                if finished {
                    skip = None;
                    continue;
                }
                if skip.is_some() {
                    continue;
                }
                match n {
                    "p" | "table" | "dl" | "figure" | "address" | "details" | "fieldset" => o.block(),
                    "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "aside"
                    | "center" | "form" | "summary" | "figcaption" | "caption" | "dt" | "dd" | "tr" => {
                        o.flush_line()
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        bold = bold.saturating_sub(1);
                        o.block();
                    }
                    "blockquote" => {
                        o.block();
                        o.indent = o.indent.saturating_sub(4);
                    }
                    "pre" => {
                        in_pre = false;
                        o.block();
                    }
                    "ul" | "ol" => {
                        if let Some((ordered, _)) = lists.pop() {
                            o.indent = o.indent.saturating_sub(if ordered { 4 } else { 2 });
                        }
                        o.bullet = None;
                        if lists.is_empty() {
                            o.block();
                        } else {
                            o.flush_line();
                        }
                    }
                    "li" => {
                        o.flush_line();
                        o.bullet = None;
                    }
                    "a" => {
                        if let Some(k) = link.take() {
                            o.space = false; // glue the [n] marker to the link text
                            o.word(&format!("[{k}]"), DIM);
                        }
                    }
                    "b" | "strong" => bold = bold.saturating_sub(1),
                    "i" | "em" | "cite" | "var" | "dfn" => ital = ital.saturating_sub(1),
                    "u" | "ins" => under = under.saturating_sub(1),
                    "s" | "strike" | "del" => strike = strike.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }

    let title = title.split_whitespace().collect::<Vec<&str>>().join(" ");
    Page { title, text: o.finish(), links }
}

fn looks_like_html(s: &str) -> bool {
    let head: String = s.chars().take(1024).collect::<String>().to_ascii_lowercase();
    ["<html", "<!doctype html", "<head", "<body", "<h1", "<p>", "<p "].iter().any(|t| head.contains(*t))
}

fn page_from(resp: &Response, width: usize, color: bool) -> Page {
    let ct = resp.content_type.to_ascii_lowercase();
    let textual = ct.is_empty()
        || ct.starts_with("text/")
        || ["html", "json", "javascript"].iter().any(|k| ct.contains(*k))
        || (ct.starts_with("application/") && ct.contains("xml"));
    if !textual {
        return Page {
            title: ct.clone(),
            text: format!("[{} bytes of {ct}: this browser can only show text]", resp.body.len()),
            links: Vec::new(),
        };
    }
    let text = decode(&resp.body, &resp.content_type);
    if ct.contains("html") || (ct.is_empty() && looks_like_html(&text)) {
        render_html(&text, &resp.url, width, color)
    } else {
        Page { title: String::new(), text: clean(&text), links: Vec::new() }
    }
}

// ───────────────────────── Browser: history + prompt ─────────────────────────

struct Browser {
    history: Vec<Url>,
    pos: usize, // index into `history` of the page on screen
    links: Vec<Url>,
    width: usize,
    color: bool,
}

impl Browser {
    /// Fetch, render and print a page. Returns the URL we actually landed on.
    fn load(&mut self, url: &Url) -> Result<Url, String> {
        let resp = fetch(url)?;
        let page = page_from(&resp, self.width, self.color);
        print_page(&resp, &page, self.color);
        self.links = page.links;
        Ok(resp.url)
    }

    /// Navigate to a new page and record it in the history.
    fn visit(&mut self, url: &Url) {
        match self.load(url) {
            Ok(landed) => {
                if !self.history.is_empty() {
                    self.history.truncate(self.pos + 1); // drop the "forward" pages
                }
                self.history.push(landed);
                self.pos = self.history.len() - 1;
            }
            Err(e) => eprintln!("error: {e}"),
        }
    }

    fn open(&mut self, input: &str) {
        match parse_input(input) {
            Ok(url) => self.visit(&url),
            Err(e) => eprintln!("error: {e}"),
        }
    }

    /// Show a page that is already in the history.
    fn go_to(&mut self, index: usize) {
        let url = self.history[index].clone();
        match self.load(&url) {
            Ok(_) => self.pos = index,
            Err(e) => eprintln!("error: {e}"),
        }
    }

    fn back(&mut self) {
        if self.pos > 0 {
            self.go_to(self.pos - 1);
        } else {
            eprintln!("no earlier page");
        }
    }

    fn forward(&mut self) {
        if self.pos + 1 < self.history.len() {
            self.go_to(self.pos + 1);
        } else {
            eprintln!("no later page");
        }
    }

    fn reload(&mut self) {
        if self.history.is_empty() {
            eprintln!("nothing to reload");
        } else {
            self.go_to(self.pos);
        }
    }

    fn follow(&mut self, n: usize) {
        if n >= 1 && n <= self.links.len() {
            let url = self.links[n - 1].clone();
            self.visit(&url);
        } else {
            eprintln!("no link numbered {n} on this page");
        }
    }
}

/// "example.com" -> https://example.com ; "./page.html" -> file://... ; full URLs pass through.
fn parse_input(s: &str) -> Result<Url, String> {
    let s = s.trim();
    if s.contains("://") {
        return Url::parse(s);
    }
    if fs::metadata(s).is_ok() {
        let abs = fs::canonicalize(s).map_err(|e| e.to_string())?;
        return Url::parse(&format!("file://{}", abs.display()));
    }
    Url::parse(&format!("https://{s}"))
}

fn print_page(resp: &Response, page: &Page, color: bool) {
    let title = if page.title.is_empty() { resp.url.to_string() } else { page.title.clone() };
    let status = if resp.status == 200 { String::new() } else { format!(" [HTTP {}]", resp.status) };
    if color {
        println!("\x1b[1;7m {title}{status} \x1b[0m\n\x1b[2m{}\x1b[0m\n", resp.url);
    } else {
        println!("=== {title}{status} ===\n{}\n", resp.url);
    }
    println!("{}", page.text);
}

fn print_links(links: &[Url]) {
    if links.is_empty() {
        println!("(no links on this page)");
    }
    for (i, u) in links.iter().enumerate() {
        println!("{:>3}. {u}", i + 1);
    }
}

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut take_flag = |name: &str| -> bool {
        let found = args.iter().any(|a| a == name);
        args.retain(|a| a != name);
        found
    };
    let dump = take_flag("--dump");
    let plain = take_flag("--plain");
    let help = take_flag("--help") || take_flag("-h");

    if help {
        println!("usage: rmbrowser [--dump] [--plain] [URL | host | file]\n\n{HELP}");
        return;
    }
    // Older Windows consoles print raw escape codes; Windows Terminal (WT_SESSION) understands them.
    let ansi_ok = !cfg!(windows) || env::var_os("WT_SESSION").is_some();
    let color = !plain && env::var_os("NO_COLOR").is_none() && io::stdout().is_terminal() && ansi_ok;
    let width = env::var("COLUMNS")
        .ok()
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(80)
        .clamp(40, 120);
    let mut browser = Browser { history: Vec::new(), pos: 0, links: Vec::new(), width, color };

    if dump {
        let target = match args.first() {
            Some(t) => t.clone(),
            None => {
                eprintln!("--dump needs a URL");
                std::process::exit(2);
            }
        };
        if let Err(e) = parse_input(&target).and_then(|url| browser.load(&url)) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        if !browser.links.is_empty() {
            println!("\nReferences:");
            print_links(&browser.links);
        }
        return;
    }

    println!("rmbrowser: type a URL, host or file path to open it. `h` for help, `q` to quit.");
    if let Some(target) = args.first() {
        browser.open(target);
    }
    let stdin = io::stdin();
    loop {
        print!("\n› ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = line.trim();
        let (cmd, arg) = match line.split_once(' ') {
            Some((c, a)) => (c, a.trim()),
            None => (line, ""),
        };
        match cmd {
            "" => {}
            "q" | "quit" | "exit" => break,
            "h" | "help" | "?" => println!("{HELP}"),
            "b" | "back" => browser.back(),
            "f" | "forward" => browser.forward(),
            "r" | "reload" => browser.reload(),
            "l" | "links" => print_links(&browser.links),
            "g" | "go" => browser.open(arg),
            _ => match cmd.parse::<usize>() {
                Ok(n) => browser.follow(n),
                Err(_) => browser.open(line),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn parses_urls() {
        let u = url("HTTP://User@Example.COM:8080/a/b?c=d#frag");
        assert_eq!((u.scheme.as_str(), u.host.as_str(), u.port), ("http", "example.com", 8080));
        assert_eq!(u.path, "/a/b?c=d");
        assert_eq!(url("https://example.com").to_string(), "https://example.com/");
    }

    #[test]
    fn resolves_links() {
        let base = url("http://a.com/x/y/z.html?q=1");
        assert_eq!(base.join("w.html").unwrap().to_string(), "http://a.com/x/y/w.html");
        assert_eq!(base.join("../w").unwrap().to_string(), "http://a.com/x/w");
        assert_eq!(base.join("/w").unwrap().to_string(), "http://a.com/w");
        assert_eq!(base.join("//b.org/p").unwrap().to_string(), "http://b.org/p");
        assert_eq!(base.join("?k=2").unwrap().to_string(), "http://a.com/x/y/z.html?k=2");
        assert_eq!(base.join("#top").unwrap(), base);
        assert!(base.join("mailto:me@example.com").is_none());
        assert!(base.join("javascript:void(0)").is_none());
    }

    #[test]
    fn decodes_entities() {
        assert_eq!(decode_entities("a &amp; b &lt;&#65;&#x42;&gt; &bogus; &"), "a & b <AB> &bogus; &");
    }

    #[test]
    fn decodes_chunked_bodies() {
        assert_eq!(dechunk(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n"), b"Wikipedia".to_vec());
    }

    #[test]
    fn renders_basic_pages() {
        let base = url("http://example.com/dir/");
        let html = "<title>T</title><h1>Hi</h1><p>one <b>two</b> <a href='x.html'>three</a>.</p>\
                    <ul><li>a<li>b</ul><script>x()</script>";
        let page = render_html(html, &base, 40, false);
        assert_eq!(page.title, "T");
        assert_eq!(page.text, "# Hi\n\none two three[1].\n\n• a\n• b");
        assert_eq!(page.links[0].to_string(), "http://example.com/dir/x.html");
    }
}
