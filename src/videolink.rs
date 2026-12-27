//! What the Download button on a video (ui/video.js) asks for, and what a saved video file is called.
//! Shared with the Android app. The message can come from any web page, so nothing in it is trusted: only a web
//! address is accepted, and whatever it leads to is saved under a video file name.

use serde_json::Value;
use url::Url;

pub const PREFIX: &str = "rmvid:";
pub const MAX_MESSAGE: usize = 8192;

/// The file endings a saved video may have.
const ENDINGS: [&str; 9] = ["mp4", "webm", "ogv", "ogg", "mov", "m4v", "mkv", "avi", "3gp"];

pub struct Wanted {
    pub url: Url,
    /// The user agent of the page, so the server is asked the way the player asked it.
    pub ua: String,
    /// The origin of the page (or frame) that shows the video, for servers that want to know where it is played.
    pub referer: Option<String>,
    /// For a video that streams in pieces: the playlists the page has loaded (see hls.rs). `url` is the first.
    pub playlists: Vec<Url>,
    /// The title of the page, which names a video that has no file name of its own.
    pub title: String,
}

/// YouTube does not allow its videos to be downloaded, so none are.
pub fn refused_host(u: &Url) -> bool {
    let host = u.host_str().unwrap_or("").trim_end_matches('.').to_ascii_lowercase();
    ["youtube.com", "youtu.be", "youtube-nocookie.com", "googlevideo.com"]
        .iter()
        .any(|d| host == *d || host.strip_suffix(d).is_some_and(|rest| rest.ends_with('.')))
}

fn web_url(s: &str) -> Option<Url> {
    let u = Url::parse(s).ok()?;
    let host = u.host_str()?;
    let own = host == "app.localhost" || host.ends_with(".app.localhost");
    (matches!(u.scheme(), "http" | "https") && !own).then_some(u)
}

/// Reads what follows PREFIX.
pub fn parse(json: &str) -> Option<Wanted> {
    let v: Value = serde_json::from_str(json).ok()?;
    let playlists: Vec<Url> = v["h"]
        .as_array()
        .map(|a| a.iter().take(8).filter_map(|p| p.as_str().and_then(web_url)).collect())
        .unwrap_or_default();
    let url = match v["u"].as_str() {
        Some(u) => web_url(u)?,
        None => playlists.first()?.clone(),
    };
    if refused_host(&url) || playlists.iter().any(refused_host) {
        return None;
    }
    if v["r"].as_str().and_then(web_url).is_some_and(|r| refused_host(&r)) {
        return None;
    }
    let title: String = v["t"].as_str().unwrap_or("").chars().take(120).collect();
    let ua = v["ua"].as_str().unwrap_or("");
    let ua =
        if ua.len() < 512 && ua.chars().all(|c| (' '..='~').contains(&c)) { ua.to_string() } else { String::new() };
    let referer = v["r"].as_str().and_then(web_url).map(|r| format!("{}/", r.origin().ascii_serialization()));
    Some(Wanted { url, ua, referer, playlists, title })
}

fn ending_of(name: &str) -> Option<&'static str> {
    let (_, e) = name.rsplit_once('.')?;
    ENDINGS.iter().copied().find(|k| e.eq_ignore_ascii_case(k))
}

/// The ending for a content type that names a kind of video file. Playlists and pieces of a stream have none.
fn ending_for_type(content_type: &str) -> Option<&'static str> {
    Some(match content_type {
        "video/mp4" | "application/mp4" | "video/x-mp4" => "mp4",
        "video/webm" => "webm",
        "video/ogg" => "ogv",
        "video/quicktime" => "mov",
        "video/x-m4v" => "m4v",
        "video/x-matroska" => "mkv",
        "video/x-msvideo" => "avi",
        "video/3gpp" => "3gp",
        _ => return None,
    })
}

/// The ending to save with, or None when the answer is not a video file. A server that only says "some bytes" (or
/// nothing) is believed when the address itself ends like a video.
#[allow(dead_code)] // Android saves through its download manager, which does not ask this first
pub fn ending_for_answer(content_type: &str, url: &Url) -> Option<&'static str> {
    let t = content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if let Some(e) = ending_for_type(&t) {
        return Some(e);
    }
    match t.as_str() {
        "" | "application/octet-stream" | "binary/octet-stream" => ending_of(url.path()),
        _ => None,
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push(h * 16 + l);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A file name made from the title of the page.
pub fn title_name(title: &str, ending: &str) -> String {
    let cleaned: String =
        title.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let stem: String = cleaned.chars().take(80).collect();
    let stem = stem.trim_matches([' ', '.']);
    format!("{}.{ending}", if stem.is_empty() { "video" } else { stem })
}

/// A file name for the video at this address, always with a video ending. `ending` is what the server said it is,
/// when that is known.
pub fn file_name(url: &Url, ending: Option<&str>) -> String {
    let last = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
    let decoded = percent_decode(last);
    let cleaned: String =
        decoded.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let cleaned = cleaned.trim_matches([' ', '.']);
    let had = ending_of(cleaned);
    let stem = match had {
        Some(_) => cleaned.rsplit_once('.').map(|(s, _)| s).unwrap_or(""),
        None => cleaned,
    };
    let stem: String = stem.chars().take(80).collect();
    let stem = stem.trim_matches([' ', '.']);
    let stem = if stem.is_empty() { "video" } else { stem };
    format!("{stem}.{}", ending.or(had).unwrap_or("mp4"))
}

/// The content type that goes with a name made by file_name (Android's download manager is told it).
#[allow(dead_code)] // only Android
pub fn mime_of(name: &str) -> &'static str {
    match ending_of(name) {
        Some("webm") => "video/webm",
        Some("ogv") | Some("ogg") => "video/ogg",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        _ if name.ends_with(".ts") => "video/mp2t",
        Some("3gp") => "video/3gpp",
        _ => "video/mp4",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn only_web_addresses_are_accepted() {
        assert!(parse(r#"{"u":"https://a.test/v.mp4","ua":"x"}"#).is_some());
        for bad in ["file:///etc/passwd", "data:video/mp4,x", "javascript:1", "http://app.localhost/x", "v.mp4"] {
            assert!(parse(&format!(r#"{{"u":"{bad}"}}"#)).is_none(), "{bad}");
        }
        let w = parse(r#"{"u":"https://a.test/v","ua":"a\r\nCookie: x","r":"https://b.test/page?q=1"}"#).unwrap();
        assert_eq!(w.ua, "");
        assert_eq!(w.referer.as_deref(), Some("https://b.test/"));
    }

    #[test]
    fn streams_are_named_after_the_page_and_youtube_is_refused() {
        let w = parse(r#"{"h":["https://a.test/m.m3u8","file:///x"],"t":"My film: part 1 | Site"}"#).unwrap();
        assert_eq!(w.playlists.len(), 1);
        assert_eq!(title_name(&w.title, "ts"), "My film part 1 Site.ts");
        assert_eq!(mime_of("a.ts"), "video/mp2t");
        for no in [
            r#"{"u":"https://rr1.googlevideo.com/videoplayback"}"#,
            r#"{"h":["https://manifest.googlevideo.com/api/x.m3u8"]}"#,
            r#"{"h":["https://cdn.test/x.m3u8"],"r":"https://m.youtube.com/watch"}"#,
        ] {
            assert!(parse(no).is_none(), "{no}");
        }
    }

    #[test]
    fn only_videos_are_saved_and_always_under_a_video_name() {
        let a = url("https://a.test/get/setup.exe");
        assert_eq!(ending_for_answer("video/mp4", &a), Some("mp4"));
        assert_eq!(ending_for_answer("text/html; charset=utf-8", &a), None);
        assert_eq!(ending_for_answer("application/octet-stream", &a), None);
        assert_eq!(ending_for_answer("application/x-msdownload", &url("https://a.test/a.mp4")), None);
        assert_eq!(ending_for_answer("", &url("https://a.test/a.webm?x=1")), Some("webm"));
        assert_eq!(ending_for_answer("application/vnd.apple.mpegurl", &url("https://a.test/a.mp4")), None);
        assert_eq!(file_name(&a, Some("mp4")), "setup.exe.mp4");
        assert_eq!(file_name(&url("https://a.test/My%20clip.MP4?t=1"), None), "My clip.mp4");
        assert_eq!(file_name(&url("https://a.test/a.mp4"), Some("webm")), "a.webm");
        assert_eq!(file_name(&url("https://a.test/%2e%2e%2F%2e%2e"), None), "_.mp4");
        assert_eq!(file_name(&url("https://a.test/"), None), "video.mp4");
    }
}
