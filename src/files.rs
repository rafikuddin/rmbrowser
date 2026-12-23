//! Small checks and commands for the files the Downloads page works on (standard library only).

use std::path::{Path, PathBuf};

/// A file name that is just a name: no folders, not "." or "..". A download is only deleted if its name passes this,
/// so a damaged `state.json` cannot make the Delete button reach outside the download folder.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
        && !name.chars().any(|c| c.is_control())
}

/// Could opening this file run a program? The Downloads page asks before opening one of these.
pub fn can_run(name: &str) -> bool {
    const ENDINGS: &[&str] = &[
        "exe",
        "msi",
        "msix",
        "msixbundle",
        "appx",
        "appxbundle",
        "appinstaller",
        "msp",
        "bat",
        "cmd",
        "com",
        "scr",
        "pif",
        "ps1",
        "vbs",
        "vbe",
        "js",
        "jse",
        "wsf",
        "wsh",
        "hta",
        "lnk",
        "url",
        "reg",
        "jar",
        "cpl",
        "msc",
        "chm",
        "inf",
        "gadget",
        "application",
        "iso",
        "img",
        "vhd",
        "vhdx",
        "sh",
        "bash",
        "run",
        "bin",
        "appimage",
        "deb",
        "rpm",
        "desktop",
        "py",
        "pl",
        "rb",
        "app",
        "pkg",
        "dmg",
        "command",
        "scpt",
        "terminal",
        "workflow",
        "docm",
        "xlsm",
        "pptm",
    ];
    let name = name.trim_end_matches(['.', ' ']);
    match name.rsplit_once('.') {
        Some((_, ending)) => ENDINGS.contains(&ending.to_ascii_lowercase().as_str()),
        // A file without an ending can be a program on Linux and macOS.
        None => true,
    }
}

/// Do two folder texts name the same folder? Trailing slashes and (as on Windows) letter case do not count.
pub fn same_folder(a: &str, b: &str) -> bool {
    let cut = |s: &str| s.trim_end_matches(['/', '\\']).replace('\\', "/");
    let (a, b) = (cut(a), cut(b));
    if cfg!(any(windows, target_os = "macos")) {
        a.eq_ignore_ascii_case(&b)
    } else {
        a == b
    }
}

/// The full path of a downloaded file, or None when the name is not a plain file name or there is no folder.
pub fn file_path(folder: &str, name: &str) -> Option<PathBuf> {
    if folder.is_empty() || !plain_name(name) {
        return None;
    }
    Some(Path::new(folder).join(name))
}

/// The arguments for `explorer` that open a folder with this file selected.
pub fn explorer_select_args(path: &str) -> Vec<String> {
    vec!["/select,".to_string(), path.replace('/', "\\")]
}

/// Opens the folder of a file with the file selected (Windows, macOS) or just the folder (elsewhere).
/// Returns false when the program could not be started.
pub fn reveal(path: &Path) -> bool {
    #[cfg(windows)]
    {
        return std::process::Command::new("explorer")
            .args(explorer_select_args(&path.to_string_lossy()))
            .spawn()
            .is_ok();
    }
    #[cfg(target_os = "macos")]
    {
        return std::process::Command::new("open").arg("-R").arg(path).spawn().is_ok();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        // No portable way to select a file: open its folder.
        let _ = path;
        false
    }
}
