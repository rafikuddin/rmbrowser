//! "View page source", "Save page" and "Create QR code for this page" from the right-click menu (computers).

use std::io::Write;
use std::path::Path;

/// The most of a page's source that is read, in characters.
const MOST: usize = 2_000_000;

/// Run in the page: its source as the site sends it (asked for again, with the page's own sign-in). Where that is not
/// possible, the page as it is now.
pub fn source_script() -> String {
    format!(
        "(()=>{{let t='';try{{const x=new XMLHttpRequest();x.open('GET',location.href.split('#')[0],false);x.send();\
         t=x.responseText}}catch(e){{}}if(!t)t='<!DOCTYPE html>\\n'+document.documentElement.outerHTML;\
         return t.slice(0,{MOST})}})()"
    )
}

/// The QR code of a text as a PNG picture, black on white with the empty border a scanner needs.
/// None when the text is too long for one.
pub fn qr_png(text: &str) -> Option<Vec<u8>> {
    const DOT: usize = 8;
    const BORDER: usize = 4;
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::M)
        .or_else(|_| qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::L))
        .ok()?;
    let side = code.width();
    let dots = code.to_colors();
    let px = (side + 2 * BORDER) * DOT;
    let mut grey = vec![255u8; px * px];
    for (i, dot) in dots.iter().enumerate() {
        if *dot == qrcode::Color::Dark {
            let (x, y) = ((i % side + BORDER) * DOT, (i / side + BORDER) * DOT);
            for row in y..y + DOT {
                grey[row * px + x..row * px + x + DOT].fill(0);
            }
        }
    }
    Some(png_grey(px, px, &grey))
}

/// A grey PNG, its data stored as it is (no compression): these pictures are small.
fn png_grey(width: usize, height: usize, pixels: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width + 1) * height);
    for row in pixels.chunks(width) {
        raw.push(0); // no filter
        raw.extend_from_slice(row);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks = raw.chunks(0xffff).count();
    for (i, block) in raw.chunks(0xffff).enumerate() {
        let n = block.len() as u16;
        zlib.push((i + 1 == blocks) as u8);
        zlib.extend_from_slice(&n.to_le_bytes());
        zlib.extend_from_slice(&(!n).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut head = Vec::new();
    head.extend_from_slice(&(width as u32).to_be_bytes());
    head.extend_from_slice(&(height as u32).to_be_bytes());
    head.extend_from_slice(&[8, 0, 0, 0, 0]); // 8 bits, grey
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [(b"IHDR", head), (b"IDAT", zlib), (b"IEND", Vec::new())] {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(&data);
        png.extend_from_slice(&body);
        png.extend_from_slice(&crc32(&body).to_be_bytes());
    }
    png
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &byte in data {
        c ^= byte as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1));
        }
    }
    !c
}

/// Writes a new file into the folder and answers its name: "name.ext", or "name (1).ext" and so on. A file that is
/// already there is never written over.
pub fn save_new(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    for n in 0..1000 {
        let name = match n {
            0 => name.to_string(),
            _ => format!("{stem} ({n}).{ext}"),
        };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join(&name)) {
            Ok(mut file) => return file.write_all(bytes).map(|()| name),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_qr_picture_is_a_square_png() {
        let png = qr_png("https://example.com/a?b=1").unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.ends_with(&[0xae, 0x42, 0x60, 0x82]));
        assert_eq!(png[16..20], png[20..24]);
        assert!(qr_png(&"x".repeat(5000)).is_none());
    }

    #[test]
    fn an_old_file_is_never_written_over() {
        let dir = std::env::temp_dir().join(format!("rm-tools-{}", std::process::id()));
        assert_eq!(save_new(&dir, "page.html", b"one").unwrap(), "page.html");
        assert_eq!(save_new(&dir, "page.html", b"two").unwrap(), "page (1).html");
        assert_eq!(std::fs::read(dir.join("page.html")).unwrap(), b"one");
        std::fs::remove_dir_all(&dir).ok();
    }
}
