//! A web address given on the command line: this is how Windows (and Linux) hand a link to RM Browser when another app
//! opens it with RM Browser. And starting RM Browser again after it has quit (standard library only).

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
