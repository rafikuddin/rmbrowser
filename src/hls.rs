//! Videos that stream in pieces as open HLS playlists (.m3u8): reading the playlists and joining the pieces.
//! Only what is open is saved. A playlist with any kind of key (encrypted or copy-protected) and a live stream are
//! refused, and nothing here tries to get around either.

use std::io::Write;
use url::Url;

/// Why a playlist is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Failed,
    Protected,
    Live,
    /// The sound is a stream of its own, which would have to be joined to the picture.
    SeparateSound,
}

/// A part of a file: (first byte, how many).
pub type Range = Option<(u64, u64)>;

/// Gets an address, or a part of it. None when that fails.
pub type Get<'a> = dyn Fn(&Url, Range) -> Option<Vec<u8>> + 'a;

/// What has to be fetched to have the whole video.
#[derive(Debug)]
pub struct Plan {
    /// The first piece of an MP4 stream. MPEG-TS streams have none.
    init: Option<(Url, Range)>,
    pieces: Vec<(Url, Range)>,
    seconds: f64,
}

impl Plan {
    /// The ending of the file the pieces make.
    pub fn ending(&self) -> &'static str {
        if self.init.is_some() {
            "mp4"
        } else {
            "ts"
        }
    }
}

const MOST_PIECES: usize = 20_000;

/// The value of an attribute in a tag such as `#EXT-X-KEY:METHOD=AES-128,URI="a,b"`.
fn attribute(line: &str, name: &str) -> Option<String> {
    let mut rest = line.split_once(':')?.1;
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => {
                let (v, n) = quoted.split_once('"')?;
                (v, n.strip_prefix(',').unwrap_or(n))
            }
            None => after.split_once(',').unwrap_or((after, "")),
        };
        if key.trim() == name {
            return Some(value.to_string());
        }
        rest = next;
    }
    None
}

/// "length@first", the first byte being optional.
fn byte_range(text: &str) -> Option<(u64, Option<u64>)> {
    let (n, at) = match text.split_once('@') {
        Some((n, at)) => (n, Some(at.trim().parse().ok()?)),
        None => (text, None),
    };
    Some((n.trim().parse().ok()?, at))
}

fn address(base: &Url, line: &str) -> Result<Url, Why> {
    let u = base.join(line).map_err(|_| Why::Failed)?;
    if matches!(u.scheme(), "http" | "https") && !crate::videolink::refused_host(&u) {
        Ok(u)
    } else {
        Err(Why::Failed)
    }
}

/// Does this line say the video is encrypted?
fn keyed(line: &str) -> bool {
    (line.starts_with("#EXT-X-KEY:") || line.starts_with("#EXT-X-SESSION-KEY:"))
        && attribute(line, "METHOD").as_deref() != Some("NONE")
}

/// The best quality of a master playlist whose sound comes with the picture.
fn best_quality(text: &str, base: &Url) -> Result<Url, Why> {
    // sound groups: (name, has a choice that is inside the picture's stream)
    let mut groups: Vec<(String, bool)> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with("#EXT-X-MEDIA:") && attribute(line, "TYPE").as_deref() == Some("AUDIO") {
            let group = attribute(line, "GROUP-ID").unwrap_or_default();
            let inside = attribute(line, "URI").is_none();
            match groups.iter_mut().find(|g| g.0 == group) {
                Some(g) => g.1 |= inside,
                None => groups.push((group, inside)),
            }
        }
    }
    let mut best: Option<(u64, Url)> = None;
    let mut split = false;
    let mut waiting: Option<(u64, bool)> = None;
    for line in text.lines().map(str::trim) {
        if keyed(line) {
            return Err(Why::Protected);
        }
        if line.starts_with("#EXT-X-STREAM-INF:") {
            let bandwidth = attribute(line, "BANDWIDTH").and_then(|v| v.parse().ok()).unwrap_or(0);
            let apart = attribute(line, "AUDIO").is_some_and(|a| groups.iter().any(|g| g.0 == a && !g.1));
            waiting = Some((bandwidth, apart));
        } else if !line.is_empty() && !line.starts_with('#') {
            if let Some((bandwidth, apart)) = waiting.take() {
                if apart {
                    split = true;
                } else if best.as_ref().map_or(true, |b| bandwidth > b.0) {
                    best = Some((bandwidth, address(base, line)?));
                }
            }
        }
    }
    best.map(|b| b.1).ok_or(if split { Why::SeparateSound } else { Why::Failed })
}

/// A media playlist: the list of pieces. An error carries how long the video is, so that the caller can tell the
/// video itself from a short advert beside it.
fn pieces(text: &str, base: &Url) -> Result<Plan, (Why, f64)> {
    let mut plan = Plan { init: None, pieces: Vec::new(), seconds: 0.0 };
    let mut ended = false;
    let mut why = None;
    let mut range: Option<(u64, Option<u64>)> = None;
    // where the last part ended, for a part that does not say where it begins
    let mut next_byte = 0u64;
    for line in text.lines().map(str::trim) {
        if keyed(line) {
            why = Some(Why::Protected);
        } else if let Some(v) = line.strip_prefix("#EXTINF:") {
            plan.seconds += v.split(',').next().and_then(|n| n.trim().parse::<f64>().ok()).unwrap_or(0.0);
        } else if line == "#EXT-X-ENDLIST" || line == "#EXT-X-PLAYLIST-TYPE:VOD" {
            ended = true;
        } else if let Some(v) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            range = byte_range(v);
        } else if line.starts_with("#EXT-X-MAP:") {
            let uri = attribute(line, "URI").ok_or((Why::Failed, 0.0))?;
            let part = attribute(line, "BYTERANGE").and_then(|v| byte_range(&v)).map(|(n, at)| (at.unwrap_or(0), n));
            let init = (address(base, &uri).map_err(|w| (w, 0.0))?, part);
            match &plan.init {
                None if plan.pieces.is_empty() => plan.init = Some(init),
                Some(old) if *old == init => {}
                // the stream changes its format halfway: the pieces would not make one file
                _ => why = why.or(Some(Why::Failed)),
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            let part = range.take().map(|(n, at)| {
                let first = at.unwrap_or(next_byte);
                next_byte = first.saturating_add(n);
                (first, n)
            });
            plan.pieces.push((address(base, line).map_err(|w| (w, 0.0))?, part));
            if plan.pieces.len() > MOST_PIECES {
                return Err((Why::Failed, plan.seconds));
            }
        }
    }
    if plan.pieces.is_empty() {
        why = why.or(Some(Why::Failed));
    } else if !ended {
        why = why.or(Some(Why::Live));
    }
    match why {
        Some(w) => Err((w, plan.seconds)),
        None => Ok(plan),
    }
}

fn text_of(get: &Get, url: &Url) -> Option<String> {
    let bytes = get(url, None)?;
    let text = String::from_utf8(bytes).ok()?;
    text.trim_start_matches('\u{feff}').starts_with("#EXTM3U").then_some(text)
}

fn one(get: &Get, url: &Url) -> Result<(Plan, bool), (Why, f64)> {
    let text = text_of(get, url).ok_or((Why::Failed, 0.0))?;
    if !text.contains("#EXT-X-STREAM-INF") {
        return pieces(&text, url).map(|p| (p, false));
    }
    let quality = best_quality(&text, url).map_err(|w| (w, 0.0))?;
    let text = text_of(get, &quality).ok_or((Why::Failed, 0.0))?;
    pieces(&text, &quality).map(|p| (p, true))
}

/// Of the playlists the page has loaded, the one of its video: the longest (adverts are short), and of equals the one
/// that offers a choice of quality.
pub fn find(get: &Get, playlists: &[Url]) -> Result<Plan, Why> {
    let mut best: Option<(Plan, bool)> = None;
    let mut refused: Option<(Why, f64)> = None;
    for url in playlists {
        match one(get, url) {
            Ok((plan, master)) => {
                let better = best.as_ref().map_or(true, |(b, b_master)| {
                    plan.seconds > b.seconds + 1.0 || (plan.seconds > b.seconds - 1.0 && master && !b_master)
                });
                if better {
                    best = Some((plan, master));
                }
            }
            Err((why, seconds)) => {
                let first = refused.map_or(true, |(w, s)| seconds > s || (w == Why::Failed && why != Why::Failed));
                if first {
                    refused = Some((why, seconds));
                }
            }
        }
    }
    match (best, refused) {
        // the long one is refused and only something short is open: that is not the video that was asked for
        (Some((plan, _)), Some((why, seconds))) if seconds > plan.seconds * 2.0 => Err(why),
        (Some((plan, _)), _) => Ok(plan),
        (None, Some((why, _))) => Err(why),
        (None, None) => Err(Why::Failed),
    }
}

/// Fetches the pieces one after another into `out`. `go_on` is asked before each piece; it waits while the download
/// is paused and says false when it is cancelled. The first bytes must look like a video, so that a made-up playlist
/// cannot be used to save something else under a video's name.
pub fn save(get: &Get, plan: &Plan, out: &mut dyn Write, go_on: &dyn Fn() -> bool) -> bool {
    let all = plan.init.iter().chain(plan.pieces.iter());
    for (i, (url, range)) in all.enumerate() {
        if !go_on() {
            return false;
        }
        let Some(bytes) = (0..3).find_map(|_| get(url, *range)) else { return false };
        if i == 0 {
            let video = if plan.init.is_some() {
                matches!(bytes.get(4..8), Some(b"ftyp" | b"styp" | b"moov"))
            } else {
                bytes.first() == Some(&0x47)
            };
            if !video {
                return false;
            }
        }
        if out.write_all(&bytes).is_err() {
            return false;
        }
    }
    out.flush().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    fn site(files: &[(&str, &str)]) -> HashMap<String, Vec<u8>> {
        files.iter().map(|(p, t)| (format!("https://v.test/{p}"), t.as_bytes().to_vec())).collect()
    }

    fn whole(files: &HashMap<String, Vec<u8>>, playlists: &[&str]) -> Result<(String, Vec<u8>), Why> {
        let get = |u: &Url, range: Range| {
            let all = files.get(u.as_str())?;
            match range {
                Some((first, n)) => all.get(first as usize..(first + n) as usize).map(<[u8]>::to_vec),
                None => Some(all.clone()),
            }
        };
        let urls: Vec<Url> = playlists.iter().map(|p| url(&format!("https://v.test/{p}"))).collect();
        let plan = find(&get, &urls)?;
        let mut out = Vec::new();
        assert!(save(&get, &plan, &mut out, &|| true));
        Ok((plan.ending().to_string(), out))
    }

    const MASTER: &str = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=100,CODECS=\"a,b\"\nlow.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=900\nhigh.m3u8\n";
    const LOW: &str = "#EXTM3U\n#EXTINF:10,\nl1.ts\n#EXT-X-ENDLIST\n";
    const HIGH: &str = "#EXTM3U\n#EXTINF:5,\nh1.ts\n#EXTINF:5,\nh2.ts\n#EXT-X-ENDLIST\n";
    const ADVERT: &str = "#EXTM3U\n#EXTINF:3,\nad.ts\n#EXT-X-ENDLIST\n";

    #[test]
    fn the_best_quality_of_the_longest_video_is_joined() {
        let files = site(&[
            ("m.m3u8", MASTER),
            ("low.m3u8", LOW),
            ("high.m3u8", HIGH),
            ("h1.ts", "Gone"),
            ("h2.ts", "Gtwo"),
            ("ad.m3u8", ADVERT),
            ("ad.ts", "Gad"),
        ]);
        assert_eq!(whole(&files, &["ad.m3u8", "low.m3u8", "m.m3u8"]), Ok(("ts".into(), b"GoneGtwo".to_vec())));
    }

    #[test]
    fn mp4_pieces_in_one_file() {
        let files = site(&[
            (
                "a.m3u8",
                "#EXTM3U\n#EXT-X-MAP:URI=\"a.mp4\",BYTERANGE=\"8@0\"\n#EXTINF:4,\n#EXT-X-BYTERANGE:2@8\na.mp4\n#EXTINF:4,\n#EXT-X-BYTERANGE:2\na.mp4\n#EXT-X-ENDLIST\n",
            ),
            ("a.mp4", "0000ftypABCD"),
        ]);
        assert_eq!(whole(&files, &["a.m3u8"]), Ok(("mp4".into(), b"0000ftypABCD".to_vec())));
    }

    #[test]
    fn protected_live_and_split_streams_are_refused() {
        let files = site(&[
            ("k.m3u8", "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:600,\n1.ts\n#EXT-X-ENDLIST\n"),
            ("live.m3u8", "#EXTM3U\n#EXTINF:6,\n1.ts\n"),
            (
                "split.m3u8",
                "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"s\",URI=\"s.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=9,AUDIO=\"s\"\nv.m3u8\n",
            ),
            ("ad.m3u8", ADVERT),
            ("ad.ts", "Gad"),
            ("not.m3u8", "<html>"),
        ]);
        assert_eq!(whole(&files, &["k.m3u8"]), Err(Why::Protected));
        // an open advert beside a protected film is not what was asked for
        assert_eq!(whole(&files, &["ad.m3u8", "k.m3u8"]), Err(Why::Protected));
        assert_eq!(whole(&files, &["live.m3u8"]), Err(Why::Live));
        assert_eq!(whole(&files, &["split.m3u8"]), Err(Why::SeparateSound));
        assert_eq!(whole(&files, &["not.m3u8"]), Err(Why::Failed));
    }

    #[test]
    fn only_video_is_written() {
        let files = site(&[("x.m3u8", "#EXTM3U\n#EXTINF:1,\nsecret\n#EXT-X-ENDLIST\n"), ("secret", "password")]);
        let get = |u: &Url, _: Range| files.get(u.as_str()).cloned();
        let plan = find(&get, &[url("https://v.test/x.m3u8")]).unwrap();
        let mut out = Vec::new();
        assert!(!save(&get, &plan, &mut out, &|| true));
        assert!(out.is_empty());
    }
}
