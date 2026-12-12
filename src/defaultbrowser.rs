//! "Default browser" in the settings: is RM Browser the browser the system opens links with, and a button that takes
//! the person to where that is set. No program can set it silently: Windows and macOS keep that choice for the
//! person. Only std is used here, so the reading of the system's answers can be tested on its own.

use std::process::Command;

/// The name Windows knows RM Browser's web links by (see packaging/windows/rm-browser.iss).
pub const PROG_ID: &str = "RMBrowserURL";
/// The launcher file on Linux (see packaging/linux/rm-browser.desktop).
pub const DESKTOP_FILE: &str = "rm-browser.desktop";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Yes,
    No,
    /// This system cannot be asked.
    Unknown,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Yes => "yes",
            Status::No => "no",
            Status::Unknown => "unknown",
        }
    }
}

/// The value of ProgId in the output of `reg query ... /v ProgId`:
///     ProgId    REG_SZ    RMBrowserURL
pub fn parse_reg_prog_id(out: &str) -> Option<String> {
    for line in out.lines() {
        let mut it = line.split_whitespace();
        if it.next().map(|w| w.eq_ignore_ascii_case("ProgId")) != Some(true) {
            continue;
        }
        if it.next() != Some("REG_SZ") {
            continue;
        }
        let rest: Vec<&str> = it.collect();
        if !rest.is_empty() {
            return Some(rest.join(" "));
        }
    }
    None
}

/// Windows: it is the default when both http and https are set to RM Browser.
pub fn windows_status(https: Option<&str>, http: Option<&str>) -> Status {
    let ours = |v: Option<&str>| v.map(|p| p.eq_ignore_ascii_case(PROG_ID)).unwrap_or(false);
    if ours(https) && ours(http) {
        Status::Yes
    } else {
        Status::No
    }
}

/// `xdg-settings get default-web-browser` prints the launcher file name on one line.
pub fn parse_xdg(out: &str) -> Option<String> {
    let l = out.lines().next()?.trim();
    if l.is_empty() {
        None
    } else {
        Some(l.to_string())
    }
}

pub fn linux_status(out: Option<&str>) -> Status {
    match out.and_then(parse_xdg) {
        Some(f) if f == DESKTOP_FILE => Status::Yes,
        Some(_) => Status::No,
        None => Status::Unknown,
    }
}

#[cfg(windows)]
fn quiet(c: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
fn quiet(c: &mut Command) -> &mut Command {
    c
}

fn run(c: &mut Command) -> Option<(bool, String)> {
    let o = quiet(c).output().ok()?;
    Some((o.status.success(), String::from_utf8_lossy(&o.stdout).to_string()))
}

#[cfg(windows)]
fn reg_prog_id(scheme: &str) -> Option<String> {
    let key = format!(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice");
    let (ok, out) = run(Command::new("reg").args(["query", &key, "/v", "ProgId"]))?;
    if ok {
        parse_reg_prog_id(&out)
    } else {
        None
    }
}

/// Asks the system. This runs a program, so call it from a worker thread.
pub fn check() -> Status {
    #[cfg(windows)]
    {
        windows_status(reg_prog_id("https").as_deref(), reg_prog_id("http").as_deref())
    }
    #[cfg(target_os = "linux")]
    {
        let out = run(Command::new("xdg-settings").args(["get", "default-web-browser"])).and_then(|(ok, out)| {
            if ok {
                Some(out)
            } else {
                None
            }
        });
        linux_status(out.as_deref())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Status::Unknown
    }
}

/// What "Make default" did: whether the system now says it is the default, and a line for the person.
pub struct Outcome {
    pub done: bool,
    pub msg: String,
}

/// Takes the person to where the default browser is chosen (or, on Linux, sets it). Runs a program: call it from a
/// worker thread.
pub fn make_default() -> Outcome {
    #[cfg(windows)]
    {
        // Windows does not let a program choose for the person; it opens the Default apps page.
        let opened = run(Command::new("cmd").args(["/C", "start", "", "ms-settings:defaultapps"])).is_some();
        let msg = if opened {
            "Windows opened Default apps. Find RM Browser in the list, choose it, then press Set default.".to_string()
        } else {
            "Could not open Windows Settings. Open Settings, Apps, Default apps and choose RM Browser.".to_string()
        };
        Outcome { done: false, msg }
    }
    #[cfg(target_os = "linux")]
    {
        match run(Command::new("xdg-settings").args(["set", "default-web-browser", DESKTOP_FILE])) {
            Some((true, _)) => Outcome { done: true, msg: "RM Browser is now the default browser.".to_string() },
            Some((false, _)) => Outcome {
                done: false,
                msg: "The system did not accept it. Open your system settings, Default applications, and choose RM Browser as the web browser.".to_string(),
            },
            None => Outcome {
                done: false,
                msg: "xdg-settings was not found. Open your system settings, Default applications, and choose RM Browser as the web browser.".to_string(),
            },
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = run(Command::new("open").arg("x-apple.systempreferences:com.apple.Desktop-Settings.extension"));
        Outcome {
            done: false,
            msg: "System Settings opened. Choose Desktop and Dock, then set Default web browser to RM Browser."
                .to_string(),
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Outcome { done: false, msg: "Choose RM Browser as the default browser in your system settings.".to_string() }
    }
}
