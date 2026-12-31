//! PDF files of this computer that are open in the editor. Each one is known by a random token: the editor's page can
//! read that file and write it back by the token, and has no way to name any other file.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

/// Larger files are not read into the editor.
const MAX: u64 = 512 * 1024 * 1024;

struct Open {
    token: String,
    path: PathBuf,
    /// When the file had last been changed as the editor read or wrote it.
    seen: Option<SystemTime>,
}

fn list() -> MutexGuard<'static, Vec<Open>> {
    static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn changed_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The token of a newly opened file.
pub fn add(path: &Path) -> String {
    let token = format!("{:032x}", rand::random::<u128>());
    list().push(Open { token: token.clone(), path: path.to_path_buf(), seen: changed_at(path) });
    token
}

pub fn path_of(token: &str) -> Option<PathBuf> {
    list().iter().find(|o| o.token == token).map(|o| o.path.clone())
}

/// The token in the editor's address (…/pdf?file=TOKEN&name=…), when there is one.
pub fn token_of(address: &str) -> Option<String> {
    let u = url::Url::parse(address).ok()?;
    let token = u.query_pairs().find(|(k, _)| k == "file").map(|(_, v)| v.into_owned());
    token.filter(|_| u.path() == "/pdf")
}

/// The file's bytes, for the editor.
pub fn read(token: &str) -> Option<Vec<u8>> {
    let path = path_of(token)?;
    if std::fs::metadata(&path).ok()?.len() > MAX {
        return None;
    }
    let seen = changed_at(&path);
    let bytes = std::fs::read(&path).ok()?;
    if let Some(o) = list().iter_mut().find(|o| o.token == token) {
        o.seen = seen;
    }
    Some(bytes)
}

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// Another program changed the file since the editor read it.
    Changed,
    Failed,
}

/// Puts `bytes` in the place of the opened file. They are written beside it first, so that a failure on the way
/// leaves the old file as it was.
pub fn save(token: &str, bytes: &[u8]) -> Result<(), SaveError> {
    let (path, seen) =
        list().iter().find(|o| o.token == token).map(|o| (o.path.clone(), o.seen)).ok_or(SaveError::Failed)?;
    if !bytes.starts_with(b"%PDF-") {
        return Err(SaveError::Failed);
    }
    // a link is followed: the file it points to is written, and the link stays a link
    let real = std::fs::canonicalize(&path).map_err(|_| SaveError::Failed)?;
    let meta = std::fs::metadata(&real).map_err(|_| SaveError::Failed)?;
    if meta.permissions().readonly() {
        return Err(SaveError::Failed);
    }
    if seen.is_some() && meta.modified().ok() != seen {
        return Err(SaveError::Changed);
    }
    let dir = real.parent().ok_or(SaveError::Failed)?;
    let beside = dir.join(format!(".rm-saving-{:016x}.tmp", rand::random::<u64>()));
    let written = std::fs::write(&beside, bytes)
        .and_then(|()| std::fs::set_permissions(&beside, meta.permissions()))
        .and_then(|()| std::fs::rename(&beside, &real));
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
        return Err(SaveError::Failed);
    }
    if let Some(o) = list().iter_mut().find(|o| o.token == token) {
        o.seen = changed_at(&real);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_written_back_only_as_a_pdf_and_only_if_nobody_else_changed_it() {
        let dir = std::env::temp_dir().join(format!("rm pdffile {:x}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Note sheet.pdf");
        std::fs::write(&path, b"%PDF-1.7 old").unwrap();
        let token = add(&path);
        assert_eq!(read(&token).unwrap(), b"%PDF-1.7 old");
        assert_eq!(save(&token, b"<html>"), Err(SaveError::Failed));
        assert_eq!(save("no such token", b"%PDF-1.7 x"), Err(SaveError::Failed));
        assert_eq!(save(&token, b"%PDF-1.7 new"), Ok(()));
        assert_eq!(save(&token, b"%PDF-1.7 newer"), Ok(()));
        assert_eq!(std::fs::read(&path).unwrap(), b"%PDF-1.7 newer");
        // another program writes the file
        let other = std::fs::File::options().write(true).open(&path).unwrap();
        other.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(save(&token, b"%PDF-1.7 mine"), Err(SaveError::Changed));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(token_of(&format!("rmpdf://localhost/pdf?file={token}&name=a.pdf")), Some(token));
        assert_eq!(token_of("rmpdf://localhost/pdf"), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
