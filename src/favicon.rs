//! The logo of a site, for its tab (computers and Android). ui/favicon.js sends the addresses a page names; the logo is
//! fetched here, without cookies, and handed to the toolbar as a `data:` address. Kept in memory only.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::io::Read;
use std::time::Duration;

pub const PREFIX: &str = "rmico:";
pub const MAX_MESSAGE: usize = 100_100;

/// The largest logo that is taken.
const MOST: usize = 96 * 1024;

/// The addresses in the page's message that may be used, best first.
pub fn parse(body: &str) -> Vec<String> {
    let Some(list) = body.strip_prefix(PREFIX).filter(|_| body.len() < MAX_MESSAGE) else { return vec![] };
    let list: Vec<String> = serde_json::from_str(list).unwrap_or_default();
    list.into_iter()
        .take(4)
        .filter(|a| a.starts_with("http://") || a.starts_with("https://") || a.starts_with("data:image/"))
        .collect()
}

/// What kind of picture these bytes are; None for anything else (a "not found" page, say).
fn kind(bytes: &[u8]) -> Option<&'static str> {
    let start = |m: &[u8]| bytes.starts_with(m);
    if start(b"\x89PNG") {
        Some("image/png")
    } else if start(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if start(b"GIF8") {
        Some("image/gif")
    } else if start(&[0, 0, 1, 0]) {
        Some("image/x-icon")
    } else if start(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
        let head = head.trim_start_matches('\u{feff}').trim_start();
        (head.starts_with("<svg") || (head.starts_with("<?xml") && head.contains("<svg"))).then_some("image/svg+xml")
    }
}

/// The first of these that is a picture, as a `data:` address.
pub fn fetch(list: &[String]) -> Option<String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(8)).build();
    list.iter().find_map(|address| {
        if address.starts_with("data:image/") {
            return (address.len() < MOST * 4 / 3).then(|| address.clone());
        }
        let answer = agent.get(address).call().ok()?;
        let mut bytes = Vec::new();
        answer.into_reader().take(MOST as u64 + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() > MOST {
            return None;
        }
        Some(format!("data:{};base64,{}", kind(&bytes)?, STANDARD.encode(&bytes)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn only_picture_addresses_are_taken_from_the_page() {
        let body = r#"rmico:["javascript:alert(1)","https://a.test/i.png","file:///x","data:image/png;base64,AA"]"#;
        assert_eq!(parse(body), ["https://a.test/i.png", "data:image/png;base64,AA"]);
        assert!(parse("rmico:nonsense").is_empty() && parse("other").is_empty());
    }

    #[test]
    fn a_page_in_place_of_a_logo_is_passed_over() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in server.incoming().take(2) {
                let mut s = stream.unwrap();
                let mut asked = [0u8; 1024];
                let n = s.read(&mut asked).unwrap();
                let body: &[u8] = if asked[..n].starts_with(b"GET /no") { b"<html>not found" } else { b"\x89PNGdata" };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(body);
            }
        });
        let got = fetch(&[format!("{base}/no"), format!("{base}/yes")]).unwrap();
        assert!(got.starts_with("data:image/png;base64,"));
    }
}
