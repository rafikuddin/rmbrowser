//! Updates. Every build made on GitHub is published as the release "latest", together with a small
//! file called update.json that lists the files and their SHA-256. This file looks for that,
//! downloads the one for this system, checks it, and starts it when the user restarts.
//!
//! Windows: runs the installer silently (it replaces the files and starts the browser again).
//! macOS: swaps the .app for the new one and opens it.
//! Linux: cannot replace itself (installed by the system), so the page offers a download link.
//! Android: the phone app uses the checking and downloading here; Android's own installer asks the person to confirm.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Number of the GitHub build that made this program. 0 means it was built by hand.
pub fn build() -> u64 {
    option_env!("RM_BUILD").and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// "owner/repo" of the GitHub repository to ask for updates. Set when the program is built on GitHub.
pub fn repo() -> Option<&'static str> {
    option_env!("RM_UPDATE_REPO").map(str::trim).filter(|s| s.contains('/'))
}

pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "macos",
        "android" => "android",
        _ => "linux",
    }
}

/// True where the program can replace itself.
pub fn can_self_update() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

pub fn arch_label() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "64-bit"
    } else {
        "32-bit"
    }
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    build: u64,
    files: HashMap<String, FileInfo>,
}

#[derive(Deserialize)]
struct FileInfo {
    name: String,
    sha256: String,
    #[serde(default)]
    size: u64,
    /// The phone app only: signed with GitHub's throw-away key, so no installed copy accepts it as an update.
    #[serde(default)]
    test_key: bool,
}

/// A newer build that is ready to download.
#[derive(Clone, Debug)]
pub struct Found {
    pub version: String,
    pub build: u64,
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    #[allow(dead_code)] // the phone app reads it
    pub test_key: bool,
}

/// What the About page shows.
#[derive(Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        manual: bool,
    },
    Downloading {
        version: String,
        percent: u8,
    },
    Ready {
        version: String,
    },
    /// The phone app only: there is a newer build but Android would refuse to install it.
    #[allow(dead_code)]
    Blocked {
        version: String,
        message: String,
    },
    Error {
        message: String,
    },
    Off,
}

/// Results that worker threads send back to the main thread.
pub enum Msg {
    Checked { result: Result<Option<Found>, String>, user: bool },
    Progress(u8),
    Downloaded(Result<PathBuf, String>),
}

fn describe(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(404, _) => {
            "No published build was found. If the GitHub repository is private, the browser cannot read it.".into()
        }
        other => crate::oauth::http_err(other),
    }
}

fn updates_dir() -> Result<PathBuf, String> {
    let dir = dirs::data_dir().ok_or("No data folder")?.join("rm-browser").join("updates");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Asks GitHub for the newest build. Ok(None) means this one is the newest.
pub fn check() -> Result<Option<Found>, String> {
    let repo = repo().ok_or_else(|| "Updates are not set up in this build.".to_string())?;
    let base = format!("https://github.com/{repo}/releases/download/latest");
    let agent =
        ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout(Duration::from_secs(30)).build();
    let m: Manifest =
        agent.get(&format!("{base}/update.json")).call().map_err(describe)?.into_json().map_err(|e| e.to_string())?;
    if m.build <= build() {
        return Ok(None);
    }
    // A newer build exists but has no file for this system (for example its build failed): nothing to do.
    let Some(f) = m.files.get(platform()) else { return Ok(None) };
    Ok(Some(Found {
        version: m.version,
        build: m.build,
        name: f.name.clone(),
        url: format!("{base}/{}", f.name),
        sha256: f.sha256.to_lowercase(),
        size: f.size,
        test_key: f.test_key,
    }))
}

fn sha256_of(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).ok()?;
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// True when this very file has been downloaded already.
#[allow(dead_code)]
pub fn kept(f: &Found) -> bool {
    !f.sha256.is_empty()
        && updates_dir().ok().and_then(|d| sha256_of(&d.join(&f.name))).as_deref() == Some(f.sha256.as_str())
}

/// True when a downloaded installer is lying there.
#[allow(dead_code)]
pub fn pending() -> bool {
    let Ok(rd) = updates_dir().and_then(|d| fs::read_dir(d).map_err(|e| e.to_string())) else { return false };
    rd.flatten().any(|e| e.path().extension().is_some_and(|x| x != "part"))
}

/// Removes downloaded installers: this program is the newest one now.
#[allow(dead_code)]
pub fn clean() {
    if let Ok(rd) = updates_dir().and_then(|d| fs::read_dir(d).map_err(|e| e.to_string())) {
        for e in rd.flatten() {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Downloads the file, reports progress every 5 percent, and checks the SHA-256.
pub fn download(f: &Found, mut progress: impl FnMut(u8)) -> Result<PathBuf, String> {
    let dir = updates_dir()?;
    // downloaded before and still the same file: nothing to fetch
    if kept(f) {
        return Ok(dir.join(&f.name));
    }
    // Older downloads are not needed any more.
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let _ = fs::remove_file(e.path());
        }
    }
    let dest = dir.join(&f.name);
    let part = dir.join(format!("{}.part", f.name));

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build();
    let resp = agent.get(&f.url).call().map_err(describe)?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(f.size);
    let mut reader = resp.into_reader();
    let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let (mut done, mut last) = (0u64, 0u8);
    let copied: Result<(), String> = loop {
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => break Err(e.to_string()),
        };
        if n == 0 {
            break Ok(());
        }
        hash.update(&buf[..n]);
        if let Err(e) = out.write_all(&buf[..n]) {
            break Err(e.to_string());
        }
        done += n as u64;
        if total > 0 {
            let pct = ((done * 100) / total).min(100) as u8;
            if pct >= last.saturating_add(5) {
                last = pct;
                progress(pct);
            }
        }
    };
    drop(out);
    if let Err(e) = copied {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !f.sha256.is_empty() && digest != f.sha256 {
        let _ = fs::remove_file(&part);
        return Err("The downloaded file did not match what was published. Try again.".into());
    }
    fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Starts the installer (Windows) or the app swap (macOS). The caller must quit right after Ok.
pub fn apply(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        return std::process::Command::new(path)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    #[cfg(target_os = "macos")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // .../RM Browser.app/Contents/MacOS/rm-browser
        let app = exe.ancestors().nth(3).map(Path::to_path_buf).ok_or("Cannot find the app")?;
        if app.extension().map(|e| e != "app").unwrap_or(true) {
            return Err("RM Browser is not running from an app, so it cannot replace itself.".into());
        }
        let probe = app.parent().ok_or("Cannot find the app folder")?.join(".rm-update-test");
        fs::write(&probe, b"x").map_err(|_| {
            "The app's folder is not writable. Download the update and replace the app by hand.".to_string()
        })?;
        let _ = fs::remove_file(probe);
        // Waits for this program to quit, swaps the app (the old one comes back if anything fails), opens it.
        let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.3; done
T=$(mktemp -d)
if ditto -xk "$2" "$T" && [ -d "$T/RM Browser.app" ] && mv "$3" "$3.old"; then
  if mv "$T/RM Browser.app" "$3"; then rm -rf "$3.old"; else mv "$3.old" "$3"; fi
fi
rm -rf "$T"
open "$3"
"#;
        return std::process::Command::new("sh")
            .arg("-c")
            .arg(script)
            .arg("sh")
            .arg(std::process::id().to_string())
            .arg(path)
            .arg(&app)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        Err("This system installs updates itself. Use the download link instead.".into())
    }
}
