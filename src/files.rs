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

/// A name a person typed for Rename: the name to use, or None when a file cannot be called that. The rules are
/// those of Windows (the strictest), on every system.
pub fn new_name(raw: &str) -> Option<&str> {
    let name = raw.trim();
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| ('1'..='9').contains(&c)));
    (plain_name(name)
        && !name.contains(['<', '>', '"', '|', '?', '*'])
        && !name.ends_with('.')
        && !device
        && name.len() <= 240)
        .then_some(name)
}

/// Why a downloaded file was not renamed.
#[derive(Debug, PartialEq)]
pub enum RenameError {
    /// It is not where it was saved any more.
    Missing,
    /// Another file already has the new name.
    Taken,
    Failed(String),
}

/// Renames a file inside its folder. `new` comes from [`new_name`]. Another file is never written over.
pub fn rename(folder: &str, old: &str, new: &str) -> Result<(), RenameError> {
    let from = file_path(folder, old).filter(|p| p.is_file()).ok_or(RenameError::Missing)?;
    let to = file_path(folder, new).ok_or_else(|| RenameError::Failed("not a file name".into()))?;
    // Windows and macOS see "A.txt" and "a.txt" as one file, so a change of capitals looks for that exact name.
    let taken = if old.to_lowercase() == new.to_lowercase() {
        std::fs::read_dir(folder).map_or(true, |mut list| list.any(|e| e.map_or(true, |e| e.file_name() == new)))
    } else {
        to.symlink_metadata().is_ok()
    };
    if taken {
        return Err(RenameError::Taken);
    }
    std::fs::rename(from, to).map_err(|e| RenameError::Failed(e.to_string()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_names() {
        assert_eq!(new_name("  Sales Report.xlsx "), Some("Sales Report.xlsx"));
        assert_eq!(new_name("রিপোর্ট.pdf"), Some("রিপোর্ট.pdf"));
        for bad in [
            "", "  ", ".", "..", "a/b", "a\\b", "a:b", "a?b", "a*", "a|b", "<a>", "a\"b", "end.", "CON", "nul.txt",
            "Com1.log",
        ] {
            assert_eq!(new_name(bad), None, "{bad:?}");
        }
        assert!(new_name("console.txt").is_some() && new_name("com10").is_some());
    }

    #[test]
    fn rename_never_writes_over_another_file() {
        let dir = std::env::temp_dir().join(format!("rmb-rename-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let folder = dir.to_str().unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        assert_eq!(rename(folder, "a.txt", "b.txt"), Err(RenameError::Taken));
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b");
        assert_eq!(rename(folder, "a.txt", "c.txt"), Ok(()));
        assert_eq!(std::fs::read_to_string(dir.join("c.txt")).unwrap(), "a");
        assert_eq!(rename(folder, "c.txt", "C.txt"), Ok(()));
        assert!(dir.join("C.txt").exists());
        assert_eq!(rename(folder, "gone.txt", "d.txt"), Err(RenameError::Missing));
        assert_eq!(rename(folder, "../a.txt", "d.txt"), Err(RenameError::Missing));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
