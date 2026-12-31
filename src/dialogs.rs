//! Native "choose a folder" and "Save as" windows. No extra program is added to the browser: every system already
//! has one (Windows: PowerShell with the Windows Forms dialogs, macOS: osascript, Linux: zenity or kdialog).
//! Both calls block until the window is closed, so call them from a worker thread when the page is waiting.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A window that nobody answers is given up on after this long.
const DIALOG_LIMIT: Duration = Duration::from_secs(600);

/// What one try with one program gave.
#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    Chosen(String),
    Cancelled,
    /// The program is not installed.
    Missing,
    Failed(String),
}

pub(crate) struct Cmd {
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    /// Values are handed over as environment variables, so no quoting of odd file names is ever needed.
    pub(crate) envs: Vec<(&'static str, String)>,
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// A file name that is safe to create in a folder: no folders in it, none of the characters Windows refuses, and not
/// empty. (A web address can end in anything.)
pub fn safe_file_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let mut name: String =
        last.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    // Windows drops trailing dots and spaces, so cut them in any mix ("name. . ").
    name = name.trim_start().trim_end_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    if name.is_empty() {
        return "download".to_string();
    }
    // Very long names are cut in the middle of the name, not at the ending (".zip").
    if name.chars().count() > 150 {
        let (stem, ext) = match name.rfind('.') {
            Some(i) if name.chars().count() - name[..i].chars().count() <= 12 => {
                (name[..i].to_string(), name[i..].to_string())
            }
            _ => (name.clone(), String::new()),
        };
        let keep = 150usize.saturating_sub(ext.chars().count());
        name = format!("{}{}", stem.chars().take(keep).collect::<String>(), ext);
    }
    // Windows keeps these names for devices.
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        name.insert(0, '_');
    }
    name
}

// ---------------------------------------------------------------- Windows

/// PowerShell takes a script as base64 of UTF-16 text (`-EncodedCommand`), which needs no quoting at all.
pub(crate) fn ps_encode(script: &str) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n =
            (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}

/// The script shows the window on top of everything (a hidden window owns it) and prints the answer as UTF-8.
/// A cancelled window prints nothing.
pub(crate) fn windows_script(save: bool) -> String {
    let head = "Add-Type -AssemblyName System.Windows.Forms\n\
        [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)\n\
        $owner = New-Object System.Windows.Forms.Form -Property @{TopMost = $true}\n\
        $ok = [System.Windows.Forms.DialogResult]::OK\n";
    let dir_ok = "($env:RM_DLG_DIR -and (Test-Path -LiteralPath $env:RM_DLG_DIR))";
    if save {
        format!(
            "{head}$d = New-Object System.Windows.Forms.SaveFileDialog\n\
             $d.Title = 'Save as'\n\
             $d.OverwritePrompt = $true\n\
             $d.Filter = 'All files (*.*)|*.*'\n\
             if {dir_ok} {{ $d.InitialDirectory = $env:RM_DLG_DIR }}\n\
             $d.FileName = $env:RM_DLG_NAME\n\
             if ($d.ShowDialog($owner) -eq $ok) {{ [Console]::Out.Write($d.FileName) }}\n"
        )
    } else {
        format!(
            "{head}$d = New-Object System.Windows.Forms.FolderBrowserDialog\n\
             $d.Description = 'Choose where downloads are saved'\n\
             $d.ShowNewFolderButton = $true\n\
             if {dir_ok} {{ $d.SelectedPath = $env:RM_DLG_DIR }}\n\
             if ($d.ShowDialog($owner) -eq $ok) {{ [Console]::Out.Write($d.SelectedPath) }}\n"
        )
    }
}

pub(crate) fn windows_cmd(save: bool, dir: &str, name: &str) -> Cmd {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let full = format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe");
    Cmd {
        program: if Path::new(&full).is_file() { full } else { "powershell.exe".to_string() },
        args: vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-STA".into(),
            "-WindowStyle".into(),
            "Hidden".into(),
            "-EncodedCommand".into(),
            ps_encode(&windows_script(save)),
        ],
        envs: vec![("RM_DLG_DIR", dir.to_string()), ("RM_DLG_NAME", name.to_string())],
    }
}

// ---------------------------------------------------------------- macOS

pub(crate) fn mac_cmd(save: bool, dir: &str, name: &str) -> Cmd {
    let start =
        if Path::new(dir).is_dir() { " default location (POSIX file (system attribute \"RM_DLG_DIR\"))" } else { "" };
    let script = if save {
        format!("POSIX path of (choose file name with prompt \"Save as\" default name (system attribute \"RM_DLG_NAME\"){start})")
    } else {
        format!("POSIX path of (choose folder with prompt \"Choose where downloads are saved\"{start})")
    };
    Cmd {
        program: "osascript".to_string(),
        args: vec!["-e".to_string(), script],
        envs: vec![("RM_DLG_DIR", dir.to_string()), ("RM_DLG_NAME", name.to_string())],
    }
}

// ---------------------------------------------------------------- Linux and the rest

pub(crate) fn linux_cmds(save: bool, dir: &str, name: &str) -> Vec<Cmd> {
    let start = if save {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    } else {
        format!("{}/", dir.trim_end_matches('/'))
    };
    let zenity = if save {
        vec![
            "--file-selection".to_string(),
            "--save".into(),
            "--confirm-overwrite".into(),
            "--title=Save as".into(),
            format!("--filename={start}"),
        ]
    } else {
        vec![
            "--file-selection".to_string(),
            "--directory".into(),
            "--title=Choose where downloads are saved".into(),
            format!("--filename={start}"),
        ]
    };
    let kdialog = if save {
        vec!["--getsavefilename".to_string(), start.clone(), "--title".into(), "Save as".into()]
    } else {
        vec![
            "--getexistingdirectory".to_string(),
            start.clone(),
            "--title".into(),
            "Choose where downloads are saved".into(),
        ]
    };
    vec![
        Cmd { program: "zenity".into(), args: zenity, envs: vec![] },
        Cmd { program: "kdialog".into(), args: kdialog, envs: vec![] },
    ]
}

// ---------------------------------------------------------------- running them

pub(crate) fn run(cmd: &Cmd, limit: Duration) -> Outcome {
    let mut c = Command::new(&cmd.program);
    c.args(&cmd.args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in &cmd.envs {
        c.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW); // no black console window next to the dialog
    }
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome::Missing,
        Err(e) => return Outcome::Failed(format!("could not open the window ({e})")),
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(60)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Outcome::Failed("the window did not close in time".to_string());
            }
        }
    };
    let mut out = Vec::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_end(&mut out);
    }
    let mut err = Vec::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_end(&mut err);
    }
    let text = String::from_utf8_lossy(&out).trim_start_matches('\u{feff}').trim_end_matches(['\r', '\n']).to_string();
    let why = String::from_utf8_lossy(&err).to_string();
    if status.success() {
        return if text.trim().is_empty() { Outcome::Cancelled } else { Outcome::Chosen(text) };
    }
    let low = why.to_lowercase();
    // zenity and kdialog answer 1 when the window is closed; osascript says "User canceled."
    if status.code() == Some(1) && (why.trim().is_empty() || low.contains("cancel")) {
        return Outcome::Cancelled;
    }
    let line = why.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("it stopped without saying why");
    Outcome::Failed(line.chars().take(120).collect())
}

/// The window that asks for a PDF file, for each system.
pub(crate) fn pdf_cmds() -> Vec<Cmd> {
    if cfg!(windows) {
        let script = "Add-Type -AssemblyName System.Windows.Forms\n\
            [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)\n\
            $owner = New-Object System.Windows.Forms.Form -Property @{TopMost = $true}\n\
            $d = New-Object System.Windows.Forms.OpenFileDialog\n\
            $d.Title = 'Open PDF'\n\
            $d.Filter = 'PDF (*.pdf)|*.pdf'\n\
            if ($d.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::Out.Write($d.FileName) }\n";
        let mut cmd = windows_cmd(false, "", "");
        cmd.args.pop();
        cmd.args.push(ps_encode(script));
        vec![cmd]
    } else if cfg!(target_os = "macos") {
        let script = "POSIX path of (choose file with prompt \"Open PDF\" of type {\"com.adobe.pdf\"})";
        vec![Cmd { program: "osascript".into(), args: vec!["-e".into(), script.into()], envs: vec![] }]
    } else {
        let zenity = ["--file-selection", "--title=Open PDF", "--file-filter=PDF | *.pdf *.PDF"];
        let kdialog = ["--getopenfilename", ".", "*.pdf *.PDF", "--title", "Open PDF"];
        vec![
            Cmd { program: "zenity".into(), args: strings(&zenity), envs: vec![] },
            Cmd { program: "kdialog".into(), args: strings(&kdialog), envs: vec![] },
        ]
    }
}

/// Asks for a PDF file to open. Ok(None) when the window is closed without choosing.
pub fn pick_pdf() -> Result<Option<PathBuf>, String> {
    answer(pdf_cmds(), "No window for choosing files was found. Install zenity or kdialog.")
}

fn pick(save: bool, dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let dir_s = dir.to_string_lossy().to_string();
    let (cmds, missing): (Vec<Cmd>, &str) = if cfg!(windows) {
        (vec![windows_cmd(save, &dir_s, name)], "Windows PowerShell could not be started.")
    } else if cfg!(target_os = "macos") {
        (vec![mac_cmd(save, &dir_s, name)], "The macOS dialog program (osascript) was not found.")
    } else {
        (linux_cmds(save, &dir_s, name), "No window for choosing files was found. Install zenity or kdialog.")
    };
    answer(cmds, missing)
}

/// Runs the first of these programs that is there and reads the path the person chose.
fn answer(cmds: Vec<Cmd>, missing: &str) -> Result<Option<PathBuf>, String> {
    for c in &cmds {
        match run(c, DIALOG_LIMIT) {
            Outcome::Chosen(text) => {
                let mut text = text.trim().to_string();
                while text.len() > 1 && (text.ends_with('/') || text.ends_with('\\')) && !text.ends_with(":\\") {
                    text.pop(); // a folder comes back with a closing slash on macOS
                }
                let p = PathBuf::from(text);
                return if p.is_absolute() {
                    Ok(Some(p))
                } else {
                    Err("The window did not give back a full path.".to_string())
                };
            }
            Outcome::Cancelled => return Ok(None),
            Outcome::Missing => continue,
            Outcome::Failed(why) => return Err(why),
        }
    }
    Err(missing.to_string())
}

/// Asks for a folder, starting in `start`. Ok(None) when the window is closed without choosing.
pub fn pick_folder(start: &Path) -> Result<Option<PathBuf>, String> {
    pick(false, start, "")
}

/// Asks where to save `name`, starting in `dir`. Ok(None) when the window is closed without choosing.
pub fn pick_save(dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    pick(true, dir, name)
}
