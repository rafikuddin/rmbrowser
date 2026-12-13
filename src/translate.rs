//! Languages, spell check and translating pages. Only std, so the rules can be tested on their own.
//!
//! - The list of preferred languages (what websites are told, and what "translate" leaves alone).
//! - Translating a page in place with Google Translate: the requests, the answers, and what is known about a tab.
//! - When to offer a translation, translate by itself, or stay quiet.

/// The languages the settings page offers: (code, name). The names are the ones Chrome shows. Keep the list in
/// ui/pages.html (LANGS) the same; the test for this file checks that.
pub const LANGS: &[(&str, &str)] = &[
    ("en-US", "English (United States)"),
    ("en-GB", "English (United Kingdom)"),
    ("en-AU", "English (Australia)"),
    ("en-CA", "English (Canada)"),
    ("en-IN", "English (India)"),
    ("en", "English"),
    ("bn", "Bangla"),
    ("hi", "Hindi"),
    ("ur", "Urdu"),
    ("ar", "Arabic"),
    ("fa", "Persian"),
    ("he", "Hebrew"),
    ("tr", "Turkish"),
    ("ru", "Russian"),
    ("uk", "Ukrainian"),
    ("pl", "Polish"),
    ("cs", "Czech"),
    ("sk", "Slovak"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("bg", "Bulgarian"),
    ("sr", "Serbian"),
    ("hr", "Croatian"),
    ("sl", "Slovenian"),
    ("el", "Greek"),
    ("de", "German"),
    ("fr", "French"),
    ("fr-CA", "French (Canada)"),
    ("es", "Spanish"),
    ("es-419", "Spanish (Latin America)"),
    ("es-MX", "Spanish (Mexico)"),
    ("pt", "Portuguese"),
    ("pt-BR", "Portuguese (Brazil)"),
    ("pt-PT", "Portuguese (Portugal)"),
    ("it", "Italian"),
    ("nl", "Dutch"),
    ("sv", "Swedish"),
    ("da", "Danish"),
    ("no", "Norwegian"),
    ("fi", "Finnish"),
    ("et", "Estonian"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("is", "Icelandic"),
    ("ga", "Irish"),
    ("cy", "Welsh"),
    ("ca", "Catalan"),
    ("eu", "Basque"),
    ("gl", "Galician"),
    ("id", "Indonesian"),
    ("ms", "Malay"),
    ("fil", "Filipino"),
    ("vi", "Vietnamese"),
    ("th", "Thai"),
    ("km", "Khmer"),
    ("my", "Burmese"),
    ("lo", "Lao"),
    ("zh-CN", "Chinese (Simplified)"),
    ("zh-TW", "Chinese (Traditional)"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("mn", "Mongolian"),
    ("ne", "Nepali"),
    ("mr", "Marathi"),
    ("gu", "Gujarati"),
    ("pa", "Punjabi"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("kn", "Kannada"),
    ("ml", "Malayalam"),
    ("si", "Sinhala"),
    ("as", "Assamese"),
    ("sw", "Swahili"),
    ("am", "Amharic"),
    ("af", "Afrikaans"),
    ("zu", "Zulu"),
    ("kk", "Kazakh"),
    ("uz", "Uzbek"),
    ("az", "Azerbaijani"),
    ("hy", "Armenian"),
    ("ka", "Georgian"),
    ("sq", "Albanian"),
    ("mk", "Macedonian"),
    ("be", "Belarusian"),
    ("ps", "Pashto"),
    ("sd", "Sindhi"),
];

/// At most this many preferred languages (and entries in each translate list).
pub const MAX_LANGS: usize = 20;

/// What the page script sends when it has looked at a page ("rmtr:" and a short JSON text).
pub const WEB_PREFIX: &str = "rmtr:";

/// The code as this list spells it ("EN-us" becomes "en-US"), or None when the list does not have it.
pub fn clean_code(raw: &str) -> Option<String> {
    let t = raw.trim().replace('_', "-");
    LANGS.iter().find(|(c, _)| c.eq_ignore_ascii_case(&t)).map(|(c, _)| (*c).to_string())
}

/// The name to show for a code. A code the list does not have is shown as it is.
pub fn name(code: &str) -> String {
    match clean_code(code) {
        Some(c) => LANGS.iter().find(|(x, _)| *x == c).map(|(_, n)| (*n).to_string()).unwrap_or(c),
        None => base(code),
    }
}

/// The language Google Translate needs for a language tag: "en-US" is "en", "zh-TW" and "zh-HK" are "zh-TW",
/// "zh" and "zh-CN" are "zh-CN". Empty when the text is not a language tag.
pub fn base(tag: &str) -> String {
    let t = tag.trim().replace('_', "-").to_ascii_lowercase();
    let mut parts = t.split('-');
    let lang = parts.next().unwrap_or("");
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
        return String::new();
    }
    let lang = match lang {
        "iw" => "he",
        "in" => "id",
        "nb" | "nn" => "no",
        "jw" => "jv",
        other => other,
    };
    if lang == "zh" {
        let traditional = parts.any(|p| matches!(p, "tw" | "hk" | "mo" | "hant"));
        return if traditional { "zh-TW" } else { "zh-CN" }.to_string();
    }
    lang.to_string()
}

pub fn default_languages() -> Vec<String> {
    vec!["en-US".to_string(), "en".to_string()]
}

pub fn is_default(list: &[String]) -> bool {
    list == default_languages().as_slice()
}

/// Keeps what the list knows, once each, in order. An empty result becomes the default list.
pub fn clean_languages(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for raw in list {
        if let Some(c) = clean_code(raw) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out.truncate(MAX_LANGS);
    if out.is_empty() {
        default_languages()
    } else {
        out
    }
}

/// The "always translate" and "never translate" lists: languages without regions, once each.
pub fn clean_list(list: &[String]) -> Vec<String> {
    let mut out = bases(list);
    out.truncate(MAX_LANGS);
    out
}

/// Adds a language at the end. False when it is not in the list, already there, or the list is full.
pub fn add_language(list: &mut Vec<String>, code: &str) -> bool {
    match clean_code(code) {
        Some(c) if !list.contains(&c) && list.len() < MAX_LANGS => {
            list.push(c);
            true
        }
        _ => false,
    }
}

/// Removes a language, but never the last one. False when nothing changed.
pub fn remove_language(list: &mut Vec<String>, code: &str) -> bool {
    if list.len() <= 1 {
        return false;
    }
    let before = list.len();
    list.retain(|c| !c.eq_ignore_ascii_case(code.trim()));
    list.len() != before
}

/// "top", "up" or "down". False when nothing moved.
pub fn move_language(list: &mut [String], code: &str, how: &str) -> bool {
    let Some(i) = list.iter().position(|c| c.eq_ignore_ascii_case(code.trim())) else { return false };
    match how {
        "top" if i > 0 => {
            list[..=i].rotate_right(1);
            true
        }
        "up" if i > 0 => {
            list.swap(i, i - 1);
            true
        }
        "down" if i + 1 < list.len() => {
            list.swap(i, i + 1);
            true
        }
        _ => false,
    }
}

/// The languages without regions and without repeats, in order: ["en-US", "en", "bn"] is ["en", "bn"].
pub fn bases(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in list {
        let b = base(c);
        if !b.is_empty() && !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

/// What the Accept-Language header would say for this list: "bn,en-US;q=0.9,en;q=0.8".
pub fn accept_header(list: &[String]) -> String {
    list.iter()
        .enumerate()
        .map(|(i, c)| {
            if i == 0 {
                c.clone()
            } else {
                let q = (10usize.saturating_sub(i)).max(1);
                format!("{};q=0.{}", c, q)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The browser arguments that tell WebView2 which languages to send. None while the list is the default one,
/// so that nothing changes for anybody who never touches it. The first two are what wry itself passes when it is
/// not given any: a program that sets its own arguments has to repeat them.
pub fn browser_args(list: &[String]) -> Option<String> {
    if is_default(list) || list.is_empty() {
        return None;
    }
    Some(format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --lang={} --accept-lang={}",
        list[0],
        list.join(",")
    ))
}

/// The language pages are translated into: the one chosen in the settings, or else the first preferred language.
pub fn target(chosen: &str, preferred: &[String]) -> String {
    if let Some(c) = clean_code(chosen) {
        return base(&c);
    }
    let first = preferred.first().map(|s| base(s)).unwrap_or_default();
    if first.is_empty() {
        "en".to_string()
    } else {
        first
    }
}

/// The languages the "translate into" list offers: the ones without a region. (The settings page has its own
/// copy of the list; the tests compare the two.)
#[allow(dead_code)]
pub fn targets() -> Vec<(&'static str, &'static str)> {
    LANGS.iter().filter(|(c, _)| base(c) == *c).copied().collect()
}

// ---------------------------------------------------------------- what the page script saw

/// The language of a page, from its lang tag and the script most of its text is in ("bengali", "han", "latin", ...).
/// A tag that does not fit the script is not believed: a page full of Bangla letters is not English because it says so.
pub fn page_language(tag: &str, script: &str) -> Option<String> {
    let tag_base = base(tag);
    let tag_base = if matches!(tag_base.as_str(), "und" | "zxx" | "mul") { String::new() } else { tag_base };
    let (family, default): (&[&str], &str) = match script {
        "bengali" => (&["bn", "as"], "bn"),
        "devanagari" => (&["hi", "mr", "ne", "sa"], "hi"),
        "arabic" => (&["ar", "fa", "ur", "ps", "sd", "ug"], "ar"),
        "cyrillic" => (&["ru", "uk", "bg", "sr", "be", "kk", "mk", "mn", "ky", "tg"], "ru"),
        "greek" => (&["el"], "el"),
        "hebrew" => (&["he", "yi"], "he"),
        "thai" => (&["th"], "th"),
        "japanese" => (&["ja"], "ja"),
        "hangul" => (&["ko"], "ko"),
        "han" => (&["zh-CN", "zh-TW"], "zh-CN"),
        "tamil" => (&["ta"], "ta"),
        "telugu" => (&["te"], "te"),
        "kannada" => (&["kn"], "kn"),
        "malayalam" => (&["ml"], "ml"),
        "gujarati" => (&["gu"], "gu"),
        "gurmukhi" => (&["pa"], "pa"),
        "sinhala" => (&["si"], "si"),
        _ => (&[], ""),
    };
    if !default.is_empty() {
        return Some(if family.contains(&tag_base.as_str()) { tag_base } else { default.to_string() });
    }
    // Latin letters (or too little text to tell): the tag is all there is.
    if tag_base.is_empty() {
        None
    } else {
        Some(tag_base)
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    /// The page is in a language the person reads, or one they asked never to be offered.
    Nothing,
    /// Ask first.
    Offer,
    /// The language is on the "always translate" list.
    Auto,
}

pub fn decide(page: &str, preferred: &[String], target: &str, always: &[String], never: &[String]) -> Action {
    let page = base(page);
    if page.is_empty() || page == base(target) || bases(preferred).contains(&page) {
        return Action::Nothing;
    }
    if always.iter().any(|c| base(c) == page) {
        return Action::Auto;
    }
    if never.iter().any(|c| base(c) == page) {
        return Action::Nothing;
    }
    Action::Offer
}

/// Puts a language on the "always" or the "never" list and takes it off the other one.
pub fn put_on_list(list: &mut Vec<String>, other: &mut Vec<String>, code: &str) -> bool {
    let b = base(code);
    if b.is_empty() || list.len() >= MAX_LANGS {
        return false;
    }
    other.retain(|c| base(c) != b);
    if !list.iter().any(|c| base(c) == b) {
        list.push(b);
    }
    true
}

// ---------------------------------------------------------------- addresses

/// scheme://host (and the port, when there is one) of a web address, to tell which site a message came from.
pub fn origin_of(url: &str) -> Option<String> {
    if !url.is_ascii() || url.bytes().any(|b| b <= b' ' || b == 0x7f) {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    let (scheme, after) = if let Some(r) = lower.strip_prefix("https://") {
        ("https", r.to_string())
    } else if let Some(r) = lower.strip_prefix("http://") {
        ("http", r.to_string())
    } else {
        return None;
    };
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    Some(format!("{}://{}", scheme, authority))
}

/// The host of an http or https address without its port, in lower case. None for anything else, for an address
/// with a user name, a space or a letter that is not plain ASCII, and for a bracketed (IPv6) host.
fn host_of(url: &str) -> Option<String> {
    let origin = origin_of(url)?;
    let after = origin.split("://").nth(1)?;
    if after.contains(['[', ']']) {
        return None;
    }
    let host = match after.rfind(':') {
        Some(i) => {
            let port = &after[i + 1..];
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            &after[..i]
        }
        None => after,
    };
    Some(host.to_string())
}

fn public_host(host: &str) -> bool {
    if host.len() > 200 || !host.contains('.') {
        return false;
    }
    if !host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.') {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.iter().any(|l| l.is_empty() || l.starts_with('-') || l.ends_with('-') || l.len() > 63) {
        return false;
    }
    // The last label is a name: a number there means an IP address.
    let tld = labels[labels.len() - 1];
    let name_like = tld.starts_with("xn--") || (tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_lowercase()));
    if !name_like {
        return false;
    }
    // The text of a page on a private network is not sent to Google; "goog" is where old translated pages live.
    !matches!(
        tld,
        "local" | "localhost" | "internal" | "lan" | "home" | "corp" | "test" | "invalid" | "onion" | "arpa" | "goog"
    )
}

/// Can the text of a tab showing this address be sent to Google to be translated? Only pages on the public web.
pub fn can_translate(url: &str) -> bool {
    host_of(url).map(|h| public_host(&h)).unwrap_or(false)
}

// ---------------------------------------------------------------- Google Translate, in place

/// What a page sends: a batch of text to translate, and what it is doing. (See ui/pagetr.js.)
pub const TEXT_PREFIX: &str = "rmtx:";
pub const STATUS_PREFIX: &str = "rmts:";

/// What one batch may be. The page script keeps well inside these; a page that does not is refused.
pub const MAX_LINES: usize = 100;
pub const MAX_LINE_BYTES: usize = 4_000;
pub const MAX_ENCODED: usize = 6_000;
pub const MAX_MESSAGE: usize = 16_000;
/// How much text one translation of a page may send in all (characters). New text that appears later counts too.
pub const BUDGET_CHARS: usize = 600_000;

pub const ENDPOINT: &str = "https://translate.googleapis.com/translate_a/single";

/// The code Google Translate uses for a language: "en-GB" is "en", "zh-TW" stays, Hebrew is "iw", Filipino "tl".
/// None for a code the list does not have.
pub fn google_code(code: &str) -> Option<String> {
    let c = clean_code(code).or_else(|| clean_code(&base(code)))?;
    let b = base(&c);
    Some(
        match b.as_str() {
            "he" => "iw",
            "fil" => "tl",
            other => other,
        }
        .to_string(),
    )
}

/// The language a page is translated from: its own language when the list has it, else "auto" (Google guesses).
pub fn source_code(lang: &str) -> String {
    google_code(lang).unwrap_or_else(|| "auto".to_string())
}

/// Percent-encoding for a query value: everything but letters, digits and - . _ ~ is written as %XX.
pub fn percent_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 15) as usize] as char);
        }
    }
    out
}

/// The address that asks Google Translate for the translation of some text. `source` and `target` are codes from
/// google_code / source_code, so nothing else can get into the address.
pub fn request_url(text: &str, source: &str, target: &str) -> String {
    format!("{ENDPOINT}?client=gtx&sl={source}&tl={target}&dt=t&ie=UTF-8&oe=UTF-8&q={}", percent_encode(text))
}

/// A batch is refused when it is not what ui/pagetr.js makes: no lines or too many, an empty line, a line with a
/// line break in it (lines are told apart by that) or a line that is too long, or more text than one request carries.
pub fn check_batch(lines: &[String]) -> Result<(), &'static str> {
    if lines.is_empty() || lines.len() > MAX_LINES {
        return Err("number of lines");
    }
    let mut enc = 0;
    for l in lines {
        if l.trim().is_empty() || l.len() > MAX_LINE_BYTES || l.contains(['\n', '\r']) {
            return Err("a line");
        }
        enc += percent_encode(l).len() + 3;
    }
    if enc > MAX_ENCODED {
        return Err("size");
    }
    Ok(())
}

/// How many characters a batch spends from the budget of the page.
pub fn batch_chars(lines: &[String]) -> usize {
    lines.iter().map(|l| l.chars().count()).sum()
}

// ---- a small JSON reader (the answers are arrays of arrays; only std is used so it can be tested on its own)

#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
        *i += 1;
    }
}

fn hex4(b: &[u8], i: &mut usize) -> Option<u32> {
    let s = b.get(*i..*i + 4)?;
    let mut v = 0u32;
    for &c in s {
        v = v * 16 + (c as char).to_digit(16)?;
    }
    *i += 4;
    Some(v)
}

/// A JSON string; `b[*i]` is the opening quote. Control characters are let through as they are.
fn json_string(b: &[u8], i: &mut usize) -> Option<String> {
    *i += 1;
    let mut out: Vec<u8> = Vec::new();
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        match c {
            b'"' => return String::from_utf8(out).ok(),
            b'\\' => {
                let e = *b.get(*i)?;
                *i += 1;
                match e {
                    b'"' | b'\\' | b'/' => out.push(e),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'u' => {
                        let hi = hex4(b, i)?;
                        let ch = if (0xD800..0xDC00).contains(&hi) {
                            // the first half of a pair: 😀
                            if b.get(*i) == Some(&b'\\') && b.get(*i + 1) == Some(&b'u') {
                                let save = *i;
                                *i += 2;
                                let lo = hex4(b, i)?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00))
                                } else {
                                    *i = save;
                                    None
                                }
                            } else {
                                None
                            }
                        } else if (0xDC00..0xE000).contains(&hi) {
                            None
                        } else {
                            char::from_u32(hi)
                        };
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.unwrap_or('\u{FFFD}').encode_utf8(&mut buf).as_bytes());
                    }
                    _ => return None,
                }
            }
            _ => out.push(c),
        }
    }
}

fn json_value(b: &[u8], i: &mut usize, depth: usize) -> Option<J> {
    if depth > 24 {
        return None;
    }
    skip_ws(b, i);
    match *b.get(*i)? {
        b'[' => {
            *i += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(b, i);
                match *b.get(*i)? {
                    b']' => {
                        *i += 1;
                        return Some(J::Arr(items));
                    }
                    // Google's short form leaves an element out: [["a","b",,,1]] means [["a","b",null,null,1]].
                    b',' => {
                        items.push(J::Null);
                        *i += 1;
                    }
                    _ => {
                        items.push(json_value(b, i, depth + 1)?);
                        skip_ws(b, i);
                        match *b.get(*i)? {
                            b',' => *i += 1,
                            b']' => {}
                            _ => return None,
                        }
                    }
                }
            }
        }
        b'"' => Some(J::Str(json_string(b, i)?)),
        b't' if b[*i..].starts_with(b"true") => {
            *i += 4;
            Some(J::Bool(true))
        }
        b'f' if b[*i..].starts_with(b"false") => {
            *i += 5;
            Some(J::Bool(false))
        }
        b'n' if b[*i..].starts_with(b"null") => {
            *i += 4;
            Some(J::Null)
        }
        b'-' | b'0'..=b'9' => {
            let start = *i;
            while *i < b.len() && matches!(b[*i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                *i += 1;
            }
            std::str::from_utf8(&b[start..*i]).ok()?.parse::<f64>().ok().map(J::Num)
        }
        _ => None,
    }
}

/// Reads a JSON text (arrays, strings, numbers, true, false, null). None for anything else, and for text nested
/// deeper than 24 levels.
pub fn parse_json(text: &str) -> Option<J> {
    let b = text.as_bytes();
    let mut i = 0;
    let v = json_value(b, &mut i, 0)?;
    skip_ws(b, &mut i);
    if i == b.len() {
        Some(v)
    } else {
        None
    }
}

/// The translated text in Google's answer: the first parts of the first list, put together.
/// The answer looks like [[["Hola","Hello",null,null,10]],null,"en"] (one part for each sentence or line).
pub fn parse_single(answer: &str) -> Option<String> {
    if answer.len() > 2_000_000 {
        return None;
    }
    let J::Arr(top) = parse_json(answer)? else { return None };
    let J::Arr(parts) = top.first()? else { return None };
    let mut out = String::new();
    for part in parts {
        if let J::Arr(p) = part {
            if let Some(J::Str(t)) = p.first() {
                out.push_str(t);
            }
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// The lines of a translation. The lines were sent as one text with a line break between them; they come back the
/// same way. None when the answer does not have as many lines as were sent, or has an empty one (it is not known
/// which line went where).
pub fn align(text: &str, n: usize) -> Option<Vec<String>> {
    if n == 0 {
        return None;
    }
    let text = text.trim_end_matches(['\n', '\r']);
    if n == 1 {
        let t = text.split('\n').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        return if t.is_empty() { None } else { Some(vec![t]) };
    }
    let parts: Vec<String> = text.split('\n').map(|s| s.trim().to_string()).collect();
    if parts.len() != n || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    Some(parts)
}

/// Translates a batch of lines. `get` asks for an address and gives the answer's text (or says why not). The lines go
/// in one request; when the answer does not line up with them, each line is asked for on its own (until `deadline`).
/// A failed request ends the batch: asking again would only ask Google more.
pub fn translate_batch(
    lines: &[String],
    source: &str,
    target: &str,
    get: &mut dyn FnMut(&str) -> Result<String, String>,
    deadline: std::time::Instant,
) -> Result<Vec<String>, String> {
    check_batch(lines).map_err(|e| format!("The page sent text that cannot be translated ({e})."))?;
    let unreadable = || "Google Translate sent an answer that could not be read.".to_string();
    let body = get(&request_url(&lines.join("\n"), source, target))?;
    match parse_single(&body) {
        Some(text) => {
            if let Some(v) = align(&text, lines.len()) {
                return Ok(v);
            }
        }
        None => {
            if lines.len() == 1 {
                return Err(unreadable());
            }
        }
    }
    if lines.len() == 1 {
        return Err(unreadable());
    }
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        if std::time::Instant::now() > deadline {
            return Err("Translating took too long.".to_string());
        }
        let body = get(&request_url(l, source, target))?;
        let t = parse_single(&body).ok_or_else(unreadable)?;
        let t = t.split('\n').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        out.push(if t.is_empty() { l.clone() } else { t });
    }
    Ok(out)
}

// ---------------------------------------------------------------- what is known about a tab

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Showing the page as it is.
    Idle,
    /// The text of the page is being translated.
    Working,
    /// The page is translated (text that appears later is translated too).
    Done,
    /// Translating did not work (see `error`).
    Failed,
}

#[derive(Clone, Debug)]
pub struct TabTr {
    /// The page script's own id for the page it is in: a different one means a new page.
    pub pid: String,
    pub phase: Phase,
    /// The tab has had a translation offered or started, so the address bar keeps its translate button.
    pub offered: bool,
    /// The language of the page ("" when it is not known).
    pub lang: String,
    /// The language the page is translated into.
    pub target: String,
    /// Which translation this is. Answers for an older one are dropped.
    pub run: u32,
    /// Characters this translation may still send.
    pub budget: usize,
    /// Text was left out because the page has too much of it.
    pub limited: bool,
    pub error: String,
}

impl Default for TabTr {
    fn default() -> Self {
        TabTr {
            pid: String::new(),
            phase: Phase::Idle,
            offered: false,
            lang: String::new(),
            target: String::new(),
            run: 0,
            budget: BUDGET_CHARS,
            limited: false,
            error: String::new(),
        }
    }
}

/// A page id from the page script: letters and digits, up to 40 of them.
pub fn clean_pid(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.len() > 40 || !raw.bytes().all(|b| b.is_ascii_alphanumeric()) {
        None
    } else {
        Some(raw.to_string())
    }
}

impl TabTr {
    /// A page began in this tab. True when it is a new page (everything about the old one is forgotten).
    pub fn fresh(&mut self, pid: &str) -> bool {
        if self.pid == pid {
            return false;
        }
        let run = self.run.wrapping_add(1);
        *self = TabTr::default();
        self.pid = pid.to_string();
        self.run = run;
        true
    }

    /// The first message of a page can be lost; the page is then known from its first batch.
    pub fn adopt(&mut self, pid: &str) {
        if self.pid.is_empty() {
            self.pid = pid.to_string();
        }
    }

    /// Starts a translation into `target`. Gives its number.
    pub fn start(&mut self, target: &str) -> u32 {
        self.run = self.run.wrapping_add(1);
        self.phase = Phase::Working;
        self.offered = true;
        self.target = target.to_string();
        self.budget = BUDGET_CHARS;
        self.limited = false;
        self.error.clear();
        self.run
    }

    /// Back to the page as it was. Gives the number that makes older answers stale.
    pub fn restore(&mut self) -> u32 {
        self.run = self.run.wrapping_add(1);
        self.phase = Phase::Idle;
        self.limited = false;
        self.error.clear();
        self.run
    }

    /// Does a batch from the page belong to the translation going on?
    pub fn accepts(&self, pid: &str, run: u32) -> bool {
        matches!(self.phase, Phase::Working | Phase::Done) && self.pid == pid && self.run == run
    }

    /// The page says it has nothing left to send. True when that made the translation "done".
    pub fn finished(&mut self, pid: &str, run: u32) -> bool {
        if self.phase == Phase::Working && self.pid == pid && self.run == run {
            self.phase = Phase::Done;
            true
        } else {
            false
        }
    }

    /// Translating failed. True when it was the translation going on.
    pub fn failed(&mut self, run: u32, msg: &str) -> bool {
        if matches!(self.phase, Phase::Working | Phase::Done) && self.run == run {
            self.phase = Phase::Failed;
            self.error = msg.to_string();
            true
        } else {
            false
        }
    }

    /// Takes `chars` from the budget. False (and nothing is taken) when there is not enough left.
    pub fn spend(&mut self, chars: usize) -> bool {
        if chars > self.budget {
            self.limited = true;
            self.budget = 0;
            false
        } else {
            self.budget -= chars;
            true
        }
    }

    /// What the address bar's translate button shows: "" (no button), "offer", "busy", "done" or "err".
    pub fn button(&self) -> &'static str {
        match self.phase {
            Phase::Working => "busy",
            Phase::Done => "done",
            Phase::Failed => "err",
            Phase::Idle => {
                if self.offered {
                    "offer"
                } else {
                    ""
                }
            }
        }
    }
}
