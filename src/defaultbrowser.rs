//! "Default browser" in the settings: is RM Browser the browser the system opens links with, and a button that takes
//! the person to where that is set. No program can set it silently: Windows and macOS keep that choice for the
//! person. On Windows the browser also registers itself before opening Settings, so a copy that was not installed by
//! the installer is listed too.

use std::process::Command;

/// The name Windows knows RM Browser's web links by (see packaging/windows/rm-browser.iss).
pub const PROG_ID: &str = "RMBrowserURL";
/// The name RM Browser is registered under (Software\\RegisteredApplications, see the installer).
pub const APP_NAME: &str = "RM Browser";
/// The name Windows knows web page files opened with RM Browser by.
pub const FILE_PROG_ID: &str = "RMBrowserHTML";
/// The name Windows knows PDF files opened with RM Browser by.
pub const PDF_PROG_ID: &str = "RMBrowserPDF";
/// Settings, on RM Browser's own page under Default apps. An older Windows ignores the end and shows the whole list.
pub const SETTINGS_PAGE: &str = "ms-settings:defaultapps?registeredAppUser=RM%20Browser";

/// What Windows needs to list RM Browser as a web browser for this person: key, value name (None is the key's own
/// value) and text. The same entries as in packaging/windows/rm-browser.iss.
#[allow(dead_code)] // Windows, and the tests
pub fn windows_entries(exe: &str) -> Vec<(String, Option<&'static str>, String)> {
    const CLASSES: &str = r"HKCU\Software\Classes";
    let client = format!(r"HKCU\Software\Clients\StartMenuInternet\{APP_NAME}");
    let cap = format!(r"{client}\Capabilities");
    let icon = format!("{exe},0");
    let with_address = format!("\"{exe}\" \"%1\"");
    let mut all: Vec<(String, Option<&'static str>, String)> = Vec::new();
    for (id, title) in
        [(PROG_ID, "RM Browser URL"), (FILE_PROG_ID, "RM Browser HTML Document"), (PDF_PROG_ID, "PDF Document")]
    {
        all.push((format!(r"{CLASSES}\{id}"), None, title.to_string()));
        all.push((format!(r"{CLASSES}\{id}\DefaultIcon"), None, icon.clone()));
        all.push((format!(r"{CLASSES}\{id}\shell\open\command"), None, with_address.clone()));
    }
    all.push((format!(r"{CLASSES}\{PROG_ID}"), Some("URL Protocol"), String::new()));
    // "Open with" on a PDF file: the list shows this name and icon
    all.push((format!(r"{CLASSES}\{PDF_PROG_ID}\Application"), Some("ApplicationName"), APP_NAME.to_string()));
    all.push((format!(r"{CLASSES}\{PDF_PROG_ID}\Application"), Some("ApplicationIcon"), icon.clone()));
    all.push((format!(r"{CLASSES}\.pdf\OpenWithProgids"), Some(PDF_PROG_ID), String::new()));
    all.push((client.clone(), None, APP_NAME.to_string()));
    all.push((format!(r"{client}\DefaultIcon"), None, icon.clone()));
    all.push((format!(r"{client}\shell\open\command"), None, format!("\"{exe}\"")));
    all.push((cap.clone(), Some("ApplicationName"), APP_NAME.to_string()));
    all.push((cap.clone(), Some("ApplicationDescription"), "Open source. Private. Secure.".to_string()));
    all.push((cap.clone(), Some("ApplicationIcon"), icon));
    for scheme in ["http", "https"] {
        all.push((format!(r"{cap}\URLAssociations"), Some(scheme), PROG_ID.to_string()));
    }
    for ext in [".htm", ".html", ".shtml", ".xhtml"] {
        all.push((format!(r"{cap}\FileAssociations"), Some(ext), FILE_PROG_ID.to_string()));
    }
    all.push((format!(r"{cap}\FileAssociations"), Some(".pdf"), PDF_PROG_ID.to_string()));
    all.push((
        r"HKCU\Software\RegisteredApplications".to_string(),
        Some(APP_NAME),
        format!(r"Software\Clients\StartMenuInternet\{APP_NAME}\Capabilities"),
    ));
    all
}

/// Writes those entries for the program that is running. True when all were written.
#[cfg(windows)]
fn register() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut all_written = true;
    for (key, name, data) in windows_entries(&exe.display().to_string()) {
        let mut c = Command::new("reg");
        c.args(["add", &key]);
        match name {
            Some(n) => c.args(["/v", n]),
            None => c.arg("/ve"),
        };
        c.args(["/t", "REG_SZ", "/d", &data, "/f"]);
        all_written &= matches!(run(&mut c), Some((true, _)));
    }
    all_written
}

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
        // Windows does not let a program choose for the person; it opens RM Browser's page under Default apps.
        let registered = register();
        let opened = run(Command::new("cmd").args(["/C", "start", "", SETTINGS_PAGE])).is_some();
        let msg = if !opened {
            "Could not open Windows Settings. Open Settings, Apps, Default apps and choose RM Browser."
        } else if registered {
            "Windows opened Default apps. Press Set default on RM Browser's page. If you see the whole list, choose RM Browser first."
        } else {
            "Windows opened Default apps, but RM Browser could not add itself to the list. Install it with RM-Browser-Setup.exe and try again."
        }
        .to_string();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_told_how_to_open_links_and_pages() {
        let all = windows_entries(r"C:\Apps\RM Browser\rm-browser.exe");
        let get = |end: &str, name: Option<&str>| {
            all.iter().find(|(k, n, _)| k.ends_with(end) && *n == name).map(|(_, _, d)| d.as_str())
        };
        assert_eq!(get(r"RMBrowserURL\shell\open\command", None), Some(r#""C:\Apps\RM Browser\rm-browser.exe" "%1""#));
        assert_eq!(get("URLAssociations", Some("https")), Some(PROG_ID));
        assert_eq!(get("FileAssociations", Some(".html")), Some(FILE_PROG_ID));
        assert_eq!(get("FileAssociations", Some(".pdf")), Some(PDF_PROG_ID));
        assert_eq!(get(r".pdf\OpenWithProgids", Some(PDF_PROG_ID)), Some(""));
        assert_eq!(get(r"RMBrowserPDF\shell\open\command", None), Some(r#""C:\Apps\RM Browser\rm-browser.exe" "%1""#));
        assert_eq!(
            get("RegisteredApplications", Some(APP_NAME)),
            Some(r"Software\Clients\StartMenuInternet\RM Browser\Capabilities")
        );
        assert!(SETTINGS_PAGE.ends_with(&APP_NAME.replace(' ', "%20")));
    }
}
