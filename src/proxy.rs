//! The "Unblock sites" add-on: sending web pages through a proxy (SOCKS5 or HTTP CONNECT).
//! Only the standard library is used here, so this file can be tested on its own.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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
#[allow(dead_code)] // the settings page shows the whole look (`probe`); this short form is used by the tests
pub fn check(kind: &str, host: &str, port: &str) -> String {
    probe(kind, host, port, 4000).1
}

/// The quick look when the browser starts: is the saved proxy there and usable?
pub fn answers(c: &Choice) -> bool {
    probe(&c.0, &c.1, &c.2, 1500).0
}

/// Where the Cloudflare WARP command-line tool is, if WARP is installed on this computer.
pub fn warp_cli() -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Ok(dir) = std::env::var(var) {
                found.push(PathBuf::from(dir).join("Cloudflare").join("Cloudflare WARP").join("warp-cli.exe"));
            }
        }
        found.push(PathBuf::from(r"C:\Program Files\Cloudflare\Cloudflare WARP\warp-cli.exe"));
    }
    #[cfg(target_os = "macos")]
    {
        found.push(PathBuf::from("/usr/local/bin/warp-cli"));
        found.push(PathBuf::from("/opt/homebrew/bin/warp-cli"));
        found.push(PathBuf::from("/Applications/Cloudflare WARP.app/Contents/Resources/warp-cli"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        found.push(PathBuf::from("/usr/bin/warp-cli"));
        found.push(PathBuf::from("/usr/local/bin/warp-cli"));
    }
    found.into_iter().find(|p| p.is_file())
}

/// The first line of what a program printed, with control characters removed and cut to a sensible length.
fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let clean: String = line.chars().filter(|c| !c.is_control()).collect();
    if clean.chars().count() > max {
        let cut: String = clean.chars().take(max).collect();
        format!("{cut}...")
    } else {
        clean
    }
}

/// Runs the WARP tool with some words and waits at most `limit_ms`. Gives whether it finished without an error,
/// and the first line it printed (or why it did not finish).
fn run_cli(cli: &Path, args: &[&str], limit_ms: u64) -> (bool, String) {
    let mut cmd = Command::new(cli);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW); // no black console window flashing up
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (false, format!("it could not be started ({e})")),
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if started.elapsed() < Duration::from_millis(limit_ms) => {
                std::thread::sleep(Duration::from_millis(40))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return (false, "it did not answer in time".to_string());
            }
        }
    };
    // It has finished, so these reads end at once.
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut out);
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let said = if err.trim().is_empty() { first_line(&out, 110) } else { first_line(&err, 110) };
    (status.success(), said)
}

/// "Turn on Cloudflare proxy": asks the WARP tool to use its local proxy mode and to connect, then waits a few
/// seconds for the proxy to start answering at `c`. Gives whether it answers, and a sentence for the page.
/// WARP's own commands are used because the free app hides this setting. Older versions of the tool call the
/// first command `set-mode`, so both are tried.
pub fn warp_setup(cli: &Path, c: &Choice, limit_ms: u64, settle_ms: u64) -> (bool, String) {
    let target = format!("{}:{}", c.1, c.2);
    let (ok, first) = run_cli(cli, &["mode", "proxy"], limit_ms);
    if !ok {
        let (ok2, second) = run_cli(cli, &["set-mode", "proxy"], limit_ms);
        if !ok2 {
            return (
                false,
                format!(
                    "WARP did not accept the proxy setting (\"mode proxy\": {first}; \"set-mode proxy\": {second}). \
                     Do it in the WARP app instead: click the cog, then Preferences, Advanced, Configure Proxy."
                ),
            );
        }
    }
    let (ok, said) = run_cli(cli, &["connect"], limit_ms * 2);
    if !ok {
        return (
            false,
            format!(
                "WARP is set to proxy mode but would not connect ({said}). Open the WARP app once, accept its terms and \
                 switch it on, then press this button again."
            ),
        );
    }
    let started = Instant::now();
    loop {
        if probe(&c.0, &c.1, &c.2, 1500).0 {
            return (
                true,
                format!("Cloudflare WARP is in proxy mode and answers at {target}. Restart RM Browser, with Unblock sites switched on, to use it."),
            );
        }
        if started.elapsed() >= Duration::from_millis(settle_ms) {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    (
        false,
        format!(
            "WARP accepted the proxy mode and connect commands, but nothing answers at {target} yet. Wait a few seconds \
             and press Check. If it still fails, look at the proxy port in the WARP app (Preferences, Advanced)."
        ),
    )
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
