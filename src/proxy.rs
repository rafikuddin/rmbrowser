//! The "Unblock sites" add-on: sending web pages through a proxy (SOCKS5 or HTTP CONNECT).
//! Only the standard library is used here, so this file can be tested on its own.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// The proxy in use: (kind, host, port). The kind is "socks5" or "http".
pub type Choice = (String, String, String);

/// A proxy host as typed: lower case, only letters, digits, dots and dashes (a name or an IPv4 address).
pub fn clean_host(raw: &str) -> Option<String> {
    let h = raw.trim().to_ascii_lowercase();
    let ok = !h.is_empty()
        && h.len() <= 253
        && !h.starts_with(|c: char| c == '.' || c == '-')
        && !h.ends_with(|c: char| c == '.' || c == '-')
        && !h.contains("..")
        && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
    if ok {
        Some(h)
    } else {
        None
    }
}

/// A port from 1 to 65535, as text.
pub fn clean_port(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let p: u32 = t.parse().ok()?;
    if (1..=65535).contains(&p) {
        Some(p.to_string())
    } else {
        None
    }
}

/// Only two kinds exist. Anything else means SOCKS5.
pub fn clean_kind(raw: &str) -> &'static str {
    if raw.trim().eq_ignore_ascii_case("http") {
        "http"
    } else {
        "socks5"
    }
}

/// How a running browser tells a browser it opens (New window) which proxy it uses: every window of one
/// computer must use the same one, because they share one web view engine.
pub fn to_env(c: &Option<Choice>) -> String {
    match c {
        Some((k, h, p)) => format!("{k}|{h}|{p}"),
        None => "none".to_string(),
    }
}

/// The other direction. `None` means the text was not understood (then the saved settings are used).
pub fn from_env(v: &str) -> Option<Option<Choice>> {
    let v = v.trim();
    if v == "none" {
        return Some(None);
    }
    let mut it = v.split('|');
    let (k, h, p) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || !matches!(k, "socks5" | "http") {
        return None;
    }
    Some(Some((k.to_string(), clean_host(h)?, clean_port(p)?)))
}

/// Looks at the proxy and says in plain words what it found, plus whether it can be used. `wait_ms` is how long to
/// wait for each step. Run it off the main thread when it is long.
pub fn probe(kind: &str, host: &str, port: &str, wait_ms: u64) -> (bool, String) {
    let (Some(host), Some(port)) = (clean_host(host), clean_port(port)) else {
        return (false, "Type the address and the port of the proxy first.".to_string());
    };
    let target = format!("{host}:{port}");
    let addr = match target.to_socket_addrs() {
        Ok(mut list) => list.next(),
        Err(_) => None,
    };
    let Some(addr) = addr else {
        return (false, format!("Cannot find {host}. Check the address."));
    };
    let wait = Duration::from_millis(wait_ms);
    let mut s = match TcpStream::connect_timeout(&addr, wait) {
        Ok(s) => s,
        Err(_) => {
            return (
                false,
                format!(
                "Nothing answered at {target}. Start the proxy or VPN program first, then check the address and port."
            ),
            )
        }
    };
    let _ = s.set_read_timeout(Some(wait));
    let _ = s.set_write_timeout(Some(wait));
    if clean_kind(kind) == "http" {
        return (true, format!("Connected to {target}. Whether it lets pages through cannot be checked from here."));
    }
    // SOCKS5 greeting: version 5, one method, "no login".
    if s.write_all(&[5, 1, 0]).is_err() {
        return (false, format!("{target} closed the connection. Is it a SOCKS5 proxy?"));
    }
    let mut reply = [0u8; 2];
    match s.read_exact(&mut reply) {
        Ok(()) if reply == [5, 0] => (true, format!("{target} answered like a SOCKS5 proxy. It is ready to use.")),
        Ok(()) if reply[0] == 5 => (
            false,
            "This proxy asks for a user name and password, which RM Browser cannot send yet. \
Use one that needs no login."
                .to_string(),
        ),
        _ => (false, format!("Something answered at {target}, but it is not a SOCKS5 proxy. Try the HTTP type.")),
    }
}

/// The "Check" button: a few seconds, one sentence.
pub fn check(kind: &str, host: &str, port: &str) -> String {
    probe(kind, host, port, 4000).1
}

/// The quick look when the browser starts: is the saved proxy there and usable?
pub fn answers(c: &Choice) -> bool {
    probe(&c.0, &c.1, &c.2, 1500).0
}

/// Starts this program again once the running one has quit. Two copies of the web view engine cannot run with
/// different proxy settings at the same time, so the new one has to wait for the old one to be gone.
pub fn relaunch_after_exit() {
    let Ok(exe) = std::env::current_exe() else { return };
    let pid = std::process::id();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // In PowerShell's single quotes only the quote itself needs care.
        let path = exe.display().to_string().replace('\'', "''");
        let script = format!(
            "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 1500; Start-Process -FilePath '{path}'"
        );
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .env_remove("RM_PROXY")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        use std::process::Stdio;
        let _ = std::process::Command::new("sh")
            .arg("-c")
            .arg("while kill -0 \"$1\" 2>/dev/null; do sleep 0.3; done; sleep 1; exec \"$0\"")
            .arg(&exe)
            .arg(pid.to_string())
            .env_remove("RM_PROXY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}
