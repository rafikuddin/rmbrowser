//! A web address or a file given on the command line: this is how Windows (and Linux) hand a link to RM Browser when another app
//! opens it with RM Browser. Also a web page file opened with it, and starting RM Browser again after it has quit.

/// The first web address among the program's arguments (the program's own name is not one of them).
pub fn from_args(mut args: impl Iterator<Item = String>) -> Option<String> {
    args.find_map(|a| web_address(&a).or_else(|| page_file(&a)))
}

/// The first PDF file among the program's arguments.
pub fn pdf_from_args(mut args: impl Iterator<Item = String>) -> Option<std::path::PathBuf> {
    args.find_map(|a| pdf_file(&a))
}

/// The path, when the text names a PDF file that exists (as a path or a file: address).
pub fn pdf_file(arg: &str) -> Option<std::path::PathBuf> {
    let path = local_path(arg)?;
    let kind = path.extension()?.to_str()?.to_ascii_lowercase();
    (kind == "pdf" && path.is_file()).then_some(path)
}

fn local_path(arg: &str) -> Option<std::path::PathBuf> {
    if arg.starts_with("file:") {
        url::Url::parse(arg).ok()?.to_file_path().ok()
    } else if arg.starts_with('-') || arg.is_empty() {
        None
    } else {
        std::path::absolute(arg).ok()
    }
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

/// `Some(file: address)` when the text names a web page file that exists: a double click or "Open with" hands it over
/// as a path (Windows) or a file: address (Linux). Other kinds of file are not opened.
pub fn page_file(arg: &str) -> Option<String> {
    let path = local_path(arg)?;
    let kind = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(kind.as_str(), "htm" | "html" | "shtml" | "xhtml") || !path.is_file() {
        return None;
    }
    url::Url::from_file_path(&path).ok().map(String::from)
}

/// Starts this program again once the running one has quit. Two copies of the web view engine cannot run with
/// different start-up options (the languages) at the same time, so the new one has to wait for the old one to be gone.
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
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

#[cfg(test)]
mod file_tests {
    use super::*;

    #[test]
    fn only_web_page_files_that_exist_are_opened() {
        let dir = std::env::temp_dir().join(format!("rm launch {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("My page.HTML");
        let other = dir.join("notes.txt");
        std::fs::write(&page, "<p>hi</p>").unwrap();
        std::fs::write(&other, "hi").unwrap();
        let address = page_file(page.to_str().unwrap()).unwrap();
        assert!(address.starts_with("file://") && address.ends_with("My%20page.HTML"), "{address}");
        assert_eq!(page_file(&address), Some(address.clone()));
        assert_eq!(page_file(other.to_str().unwrap()), None);
        assert_eq!(page_file(dir.join("gone.html").to_str().unwrap()), None);
        assert_eq!(page_file("--flag.html"), None);
        assert_eq!(from_args(["--x".to_string(), address.clone()].into_iter()), Some(address));
        let pdf = dir.join("Scan 3.PDF");
        std::fs::write(&pdf, "%PDF-1.7").unwrap();
        assert_eq!(pdf_file(pdf.to_str().unwrap()), Some(pdf.clone()));
        assert_eq!(pdf_file(url::Url::from_file_path(&pdf).unwrap().as_str()), Some(pdf.clone()));
        assert_eq!(pdf_file(other.to_str().unwrap()), None);
        assert_eq!(pdf_file(dir.join("gone.pdf").to_str().unwrap()), None);
        assert_eq!(pdf_from_args(["--x".to_string(), pdf.display().to_string()].into_iter()), Some(pdf));
        std::fs::remove_dir_all(&dir).ok();
    }
}
