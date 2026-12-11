//! A web address given on the command line: this is how Windows (and Linux) hand a link to RM Browser when another app
//! opens it with RM Browser (standard library only).

/// The first web address among the program's arguments (the program's own name is not one of them).
pub fn from_args(mut args: impl Iterator<Item = String>) -> Option<String> {
    args.find_map(|a| web_address(&a))
}

/// `Some(address)` when the text is a plain http or https address that is safe to open in a tab.
/// Anything else (`javascript:`, `file:`, flags such as `--new-window`, text with spaces) is ignored.
pub fn web_address(arg: &str) -> Option<String> {
    let a = arg.trim();
    if a.is_empty() || a.len() > 8192 || a.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    // to_ascii_lowercase keeps every byte offset, so the same offset is a safe cut in `a`.
    let lower = a.to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &a[8..]
    } else if lower.starts_with("http://") {
        &a[7..]
    } else {
        return None;
    };
    // There has to be a host: "http://" or "http:///x" or "http://:80" is not an address.
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    if host_port.is_empty() || host_port.starts_with(':') {
        return None;
    }
    Some(a.to_string())
}
