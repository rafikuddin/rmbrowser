//! Small text helpers (standard library only).

/// Text from a server reduced to one tidy line: runs of spaces and line breaks become one space, and it is cut after
/// `max` characters (counting characters, not bytes, so a Bengali or Chinese message is never cut in the middle).
pub fn one_line(raw: &str, max: usize) -> String {
    let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() <= max {
        return joined;
    }
    let mut cut: String = joined.chars().take(max).collect();
    cut.push('\u{2026}');
    cut
}

/// Escapes text for putting between HTML tags or inside a double-quoted attribute.
pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// What the sign-in redirect said went wrong, as one sentence for the person: the error code and, when Microsoft gave
/// one, its description. `None` means nothing went wrong that is worth showing (the person only closed the window).
pub fn sign_in_problem(error: Option<&str>, description: Option<&str>) -> Option<String> {
    match error.map(str::trim).filter(|e| !e.is_empty()) {
        None | Some("access_denied") => None,
        Some(code) => {
            let code = one_line(code, 60);
            Some(match description.map(|d| one_line(d, 500)).filter(|d| !d.is_empty()) {
                Some(d) => format!("{code}: {d}"),
                None => code,
            })
        }
    }
}

/// True when `url` is the address `origin` itself or a page on it (`origin`, `origin/...`, `origin?...`, `origin#...`).
/// An address that only begins with the same letters is another site: `http://app.localhost.example.com/` and
/// `http://app.localhost@example.com/` are not on `http://app.localhost`.
pub fn is_on_origin(url: &str, origin: &str) -> bool {
    match url.strip_prefix(origin) {
        Some(rest) => rest.is_empty() || rest.starts_with(['/', '?', '#']),
        None => false,
    }
}
