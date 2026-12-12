//! Languages, spell check and translating pages. Only std, so the rules can be tested on their own.
//!
//! - The list of preferred languages (what websites are told, and what "translate" leaves alone).
//! - The address that shows a page translated by Google Translate.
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

/// (host in lower case, the rest: path, query and fragment) of an http or https address. None for anything else,
/// and for an address with a user name, a port, a space or a letter that is not plain ASCII.
fn split(url: &str) -> Option<(String, &str)> {
    if !url.is_ascii() || url.bytes().any(|b| b <= b' ' || b == 0x7f) {
        return None;
    }
    let after: &str = if url.len() > 8 && url[..8].eq_ignore_ascii_case("https://") {
        &url[8..]
    } else if url.len() > 7 && url[..7].eq_ignore_ascii_case("http://") {
        &url[7..]
    } else {
        return None;
    };
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let (authority, rest) = after.split_at(end);
    if authority.is_empty() || authority.contains(['@', ':', '[', ']']) {
        return None;
    }
    Some((authority.to_ascii_lowercase(), rest))
}

/// scheme://host of a web address, to tell which site a message came from. A port is kept here.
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
    // Names of private networks cannot be reached by Google; "goog" is where translated pages live.
    !matches!(
        tld,
        "local" | "localhost" | "internal" | "lan" | "home" | "corp" | "test" | "invalid" | "onion" | "arpa" | "goog"
    )
}

/// The address of the same page translated by Google Translate, or None when that cannot be done (a private
/// network name, an address with a port, a page that is already a translation, a language that is not on the list).
///
/// Google's form: the dots of the host become hyphens (a hyphen in the host is doubled), ".translate.goog" is added
/// and the page is asked for with _x_tr_* values in the query.
pub fn translate_url(url: &str, target: &str, interface: &str) -> Option<String> {
    let (host, rest) = split(url)?;
    if !public_host(&host) {
        return None;
    }
    let tl = clean_code(target).map(|c| base(&c))?;
    let hl = clean_code(interface).map(|c| base(&c))?;
    let label = host.replace('-', "--").replace('.', "-");
    if label.len() > 63 {
        return None;
    }
    let (path_query, fragment) = match rest.find('#') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (path, query) = match path_query.find('?') {
        Some(i) => (&path_query[..i], Some(&path_query[i + 1..])),
        None => (path_query, None),
    };
    let path = if path.is_empty() { "/" } else { path };
    let mut out = format!("https://{}.translate.goog{}?", label, path);
    if let Some(q) = query {
        if !q.is_empty() {
            out.push_str(q);
            out.push('&');
        }
    }
    out.push_str(&format!("_x_tr_sl=auto&_x_tr_tl={}&_x_tr_hl={}&_x_tr_pto=wapp{}", tl, hl, fragment));
    Some(out)
}

/// Can a tab showing this address be translated?
pub fn can_translate(url: &str) -> bool {
    translate_url(url, "en", "en").is_some()
}
