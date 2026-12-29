//! Saving a video file the person asked for with the Download button on it (ui/video.js). The web views can only be
//! told to play such a file, so the browser fetches it itself: with the cookies of the site (only for the site's own
//! address, never after a redirect to somewhere else), and only when the answer really is a video file.

use crate::hls::{self, Why};
use crate::videolink::{self, Wanted};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use url::Url;

/// The numbers of these downloads start here, far above the ones the web view's own downloads get (see dlctl).
/// They travel through the pages as JavaScript numbers, so they stay below 2^53.
const FIRST: u64 = 1 << 40;
/// No more than this many at once: a page could ask over and over.
const AT_ONCE: usize = 4;

struct Control {
    tab: u32,
    paused: AtomicBool,
    cancelled: AtomicBool,
}

static NEXT: AtomicU64 = AtomicU64::new(FIRST);

fn running() -> std::sync::MutexGuard<'static, HashMap<u64, Arc<Control>>> {
    static ALL: OnceLock<Mutex<HashMap<u64, Arc<Control>>>> = OnceLock::new();
    ALL.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn pause(op: u64) -> bool {
    running().get(&op).map(|c| c.paused.store(true, Ordering::SeqCst)).is_some()
}

pub fn resume(op: u64) -> bool {
    running().get(&op).map(|c| c.paused.store(false, Ordering::SeqCst)).is_some()
}

/// Stops a download and says which tab started it. Its thread removes the half-written file and says no more.
pub fn cancel(op: u64) -> Option<u32> {
    let c = running().remove(&op)?;
    c.cancelled.store(true, Ordering::SeqCst);
    Some(c.tab)
}

/// What the thread tells the browser.
#[derive(Debug)]
pub enum Note {
    /// The address leads to a video with this name. The answer is where to save it; None means do not.
    Found(u32, u64, String, Sender<Option<PathBuf>>),
    /// The address does not lead to a video that may be saved, or cannot be reached.
    Refused(u32, Why),
    /// "Ask where to save": the person chose the file.
    Placed(u32, u64, PathBuf, Sender<Option<PathBuf>>),
    /// The download ended: well or not.
    Done(u32, u64, PathBuf, bool),
}

/// Takes a place in the list of running downloads. None when too many are running already.
fn register(tab: u32) -> Option<(u64, Arc<Control>)> {
    let mut all = running();
    if all.len() >= AT_ONCE {
        return None;
    }
    let op = NEXT.fetch_add(1, Ordering::SeqCst);
    let c = Arc::new(Control { tab, paused: AtomicBool::new(false), cancelled: AtomicBool::new(false) });
    all.insert(op, c.clone());
    Some((op, c))
}

/// Starts a download on a thread of its own. `cookie` is what the web view would send to this address.
/// False when too many are running already.
#[allow(dead_code)] // computers
pub fn start(tab: u32, wanted: Wanted, cookie: String, tell: impl Fn(Note) + Send + 'static) -> bool {
    let Some((op, control)) = register(tab) else { return false };
    std::thread::spawn(move || {
        run(op, &control, &wanted, &cookie, &tell);
        running().remove(&op);
    });
    true
}

/// The same on the thread that calls, for Android, which has threads of its own.
#[allow(dead_code)] // Android
pub fn blocking(tab: u32, wanted: &Wanted, cookie: &str, tell: &dyn Fn(Note)) -> bool {
    let Some((op, control)) = register(tab) else { return false };
    run(op, &control, wanted, cookie, tell);
    running().remove(&op);
    true
}

/// Asks for an address, or a `Range` of it, following redirects by hand.
fn ask(
    agent: &ureq::Agent,
    wanted: &Wanted,
    cookie: &str,
    address: &Url,
    range: Option<String>,
) -> Option<(Url, ureq::Response)> {
    let mut url = address.clone();
    for _ in 0..10 {
        let mut r = agent.request_url("GET", &url).set("Accept", "*/*").set("Accept-Encoding", "identity");
        if !wanted.ua.is_empty() {
            r = r.set("User-Agent", &wanted.ua);
        }
        if let Some(referer) = &wanted.referer {
            r = r.set("Referer", referer);
        }
        if !cookie.is_empty() && url.origin() == wanted.url.origin() {
            r = r.set("Cookie", cookie);
        }
        if let Some(range) = &range {
            r = r.set("Range", range);
        }
        let resp = r.call().ok()?;
        if !(300..400).contains(&resp.status()) {
            return Some((url, resp));
        }
        url = url.join(resp.header("Location")?).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
    }
    None
}

/// A path in the same folder that is not taken: "a.mp4", "a (1).mp4", ...
fn free(target: PathBuf) -> PathBuf {
    let taken = |p: &Path| p.exists() || part(p).exists();
    if !taken(&target) {
        return target;
    }
    let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("video").to_string();
    let ext = target.extension().and_then(|s| s.to_str()).unwrap_or("mp4").to_string();
    (1..1000).map(|n| target.with_file_name(format!("{stem} ({n}).{ext}"))).find(|p| !taken(p)).unwrap_or(target)
}

/// Where the file is written until it is complete.
fn part(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

fn run(op: u64, control: &Control, wanted: &Wanted, cookie: &str, tell: &dyn Fn(Note)) {
    let tab = control.tab;
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    if !wanted.playlists.is_empty() {
        return stream(op, control, &agent, wanted, cookie, tell);
    }
    let found = ask(&agent, wanted, cookie, &wanted.url, None).and_then(|(url, resp)| {
        let ending = videolink::ending_for_answer(resp.header("Content-Type").unwrap_or(""), &url)?;
        (resp.status() == 200).then(|| (videolink::file_name(&wanted.url, Some(ending)), resp))
    });
    let Some((name, first)) = found else {
        tell(Note::Refused(tab, Why::Failed));
        return;
    };
    let (answer, chosen) = channel();
    tell(Note::Found(tab, op, name, answer));
    let Ok(Some(target)) = chosen.recv() else { return };
    let tmp = part(&target);
    let ok = fetch(&agent, control, wanted, cookie, first, &tmp) && std::fs::rename(&tmp, &target).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    if !control.cancelled.load(Ordering::SeqCst) {
        tell(Note::Done(tab, op, target, ok));
    }
}

/// The most one playlist or piece of a stream may weigh.
const MOST_PIECE: u64 = 64 << 20;

/// A video that streams in pieces: see hls.rs.
fn stream(op: u64, control: &Control, agent: &ureq::Agent, wanted: &Wanted, cookie: &str, tell: &dyn Fn(Note)) {
    let tab = control.tab;
    let stopped = || control.cancelled.load(Ordering::SeqCst);
    let get = |url: &Url, range: hls::Range| {
        let header = range.map(|(first, n)| format!("bytes={first}-{}", first.saturating_add(n).saturating_sub(1)));
        let (_, resp) = ask(agent, wanted, cookie, url, header)?;
        let status = resp.status();
        let told = length(&resp);
        if !(status == 200 || status == 206) {
            return None;
        }
        let mut bytes = Vec::new();
        resp.into_reader().take(MOST_PIECE + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MOST_PIECE || told.is_some_and(|t| (bytes.len() as u64) < t) {
            return None;
        }
        match range {
            // the server sent the whole file instead of the part
            Some((first, n)) if status == 200 => {
                bytes.get(first as usize..first.checked_add(n)? as usize).map(<[u8]>::to_vec)
            }
            Some((_, n)) => (bytes.len() as u64 == n).then_some(bytes),
            None => Some(bytes),
        }
    };
    let plan = match hls::find(&get, &wanted.playlists) {
        Ok(plan) => plan,
        Err(why) => return tell(Note::Refused(tab, why)),
    };
    let (answer, chosen) = channel();
    tell(Note::Found(tab, op, videolink::title_name(&wanted.title, plan.ending()), answer));
    let Ok(Some(target)) = chosen.recv() else { return };
    let tmp = part(&target);
    let go_on = || {
        while control.paused.load(Ordering::SeqCst) && !stopped() {
            std::thread::sleep(Duration::from_millis(200));
        }
        !stopped()
    };
    let ok = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .is_ok_and(|mut file| hls::save(&get, &plan, &mut file, &go_on))
        && std::fs::rename(&tmp, &target).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    if !stopped() {
        tell(Note::Done(tab, op, target, ok));
    }
}

fn length(resp: &ureq::Response) -> Option<u64> {
    resp.header("Content-Length").and_then(|v| v.parse().ok())
}

/// Writes the whole video into `tmp`. A pause closes the connection; going on asks for the rest, and starts again
/// from the beginning when the server cannot send only the rest.
fn fetch(
    agent: &ureq::Agent,
    control: &Control,
    wanted: &Wanted,
    cookie: &str,
    first: ureq::Response,
    tmp: &Path,
) -> bool {
    let total = length(&first);
    let Ok(mut file) = OpenOptions::new().write(true).create_new(true).open(tmp) else { return false };
    let mut answer = Some(first);
    let mut done = 0u64;
    let mut failures = 0;
    let mut buf = vec![0u8; 64 * 1024];
    let stopped = || control.cancelled.load(Ordering::SeqCst);
    loop {
        while control.paused.load(Ordering::SeqCst) && !stopped() {
            answer = None;
            std::thread::sleep(Duration::from_millis(200));
        }
        if stopped() {
            return false;
        }
        let resp = match answer.take() {
            Some(r) => Some(r),
            None => ask(agent, wanted, cookie, &wanted.url, (done > 0).then(|| format!("bytes={done}-")))
                .map(|(_, r)| r)
                .filter(|r| match r.status() {
                    206 => r.header("Content-Range").is_some_and(|v| v.starts_with(&format!("bytes {done}-"))),
                    // the whole file again: what is here already is thrown away
                    200 => {
                        done = 0;
                        file.set_len(0).and_then(|_| std::io::Seek::rewind(&mut file)).is_ok()
                    }
                    _ => false,
                }),
        };
        if let Some(resp) = resp {
            let mut body = resp.into_reader();
            loop {
                if stopped() || control.paused.load(Ordering::SeqCst) {
                    break;
                }
                match body.read(&mut buf) {
                    // no length was told: the end of the answer is the end of the file
                    Ok(0) if total.map_or(true, |t| done >= t) => return done > 0 && file.flush().is_ok(),
                    Ok(0) | Err(_) => {
                        failures += 1;
                        break;
                    }
                    Ok(n) => {
                        if file.write_all(&buf[..n]).is_err() {
                            return false;
                        }
                        done += n as u64;
                    }
                }
            }
        } else {
            failures += 1;
        }
        if failures > 3 {
            return false;
        }
    }
}

/// Where a video with this name goes in this folder.
pub fn place(folder: &Path, name: &str) -> PathBuf {
    free(folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::mpsc::Receiver;

    /// A small web server. It remembers what it was asked and sends /video.mp4 slowly, in pieces, with Range.
    fn server(body: Arc<Vec<u8>>) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<String>>> = Default::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (body, log) = (body.clone(), log.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut head = String::new();
                    let mut line = String::new();
                    while reader.read_line(&mut line).unwrap_or(0) > 2 {
                        head.push_str(&line);
                        line.clear();
                    }
                    log.lock().unwrap().push(head.clone());
                    let path = head.split(' ').nth(1).unwrap_or("").to_string();
                    let mut out = stream;
                    if path == "/away" {
                        let to = format!("http://localhost:{port}/video.mp4");
                        let _ = write!(
                            out,
                            "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        );
                    } else if path == "/page.mp4" {
                        let _ = write!(out, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi");
                    } else {
                        let from: usize = head
                            .lines()
                            .find_map(|l| l.strip_prefix("Range: bytes="))
                            .and_then(|r| r.trim_end_matches('-').parse().ok())
                            .unwrap_or(0);
                        let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                        let _ = write!(
                            out,
                            "HTTP/1.1 {status}\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n",
                            body.len() - from,
                            body.len() - 1,
                            body.len()
                        );
                        for piece in body[from..].chunks(50_000) {
                            if out.write_all(piece).is_err() {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(30));
                        }
                    }
                });
            }
        });
        (port, seen)
    }

    fn begin(url: String, cookie: &str) -> Receiver<Note> {
        let (tx, rx) = channel();
        let wanted = videolink::parse(&format!(r#"{{"u":"{url}","ua":"Test/1"}}"#)).unwrap();
        assert!(start(7, wanted, cookie.to_string(), move |n| tx.send(n).unwrap()));
        rx
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rm-video-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    // One test: the list of running downloads is shared, and only so many may run at once.
    #[test]
    fn saves_pauses_cancels_and_refuses() {
        let body: Arc<Vec<u8>> = Arc::new((0..1_500_000u32).map(|i| (i % 251) as u8).collect());
        let (port, seen) = server(body.clone());
        let dir = folder("test");
        let wait = Duration::from_secs(20);

        // paused and resumed: the rest is asked for and the file is whole
        let rx = begin(format!("http://127.0.0.1:{port}/video.mp4"), "session=abc");
        let Ok(Note::Found(7, op, name, answer)) = rx.recv_timeout(wait) else { panic!("not found") };
        assert_eq!(name, "video.mp4");
        let target = place(&dir, &name);
        answer.send(Some(target.clone())).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(pause(op));
        assert!(rx.recv_timeout(Duration::from_millis(1500)).is_err(), "a paused download does not end");
        assert!(resume(op));
        let Ok(Note::Done(7, _, path, true)) = rx.recv_timeout(wait) else { panic!("not done") };
        assert_eq!(std::fs::read(&path).unwrap(), *body);
        assert!(seen.lock().unwrap().iter().any(|h| h.contains("Range: bytes=")));
        assert!(seen.lock().unwrap().iter().all(|h| h.contains("Cookie: session=abc")));
        // the next one of the same name does not overwrite it
        assert_eq!(place(&dir, "video.mp4"), dir.join("video (1).mp4"));

        // sent on to another host: the cookie does not go there
        seen.lock().unwrap().clear();
        let rx = begin(format!("http://127.0.0.1:{port}/away"), "session=abc");
        let Ok(Note::Found(_, op, name, answer)) = rx.recv_timeout(wait) else { panic!("not found") };
        let target = place(&dir, &name);
        answer.send(Some(target.clone())).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        // cancelled: nothing more is said and nothing is left behind
        assert_eq!(cancel(op), Some(7));
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_err());
        assert!(!target.exists() && !part(&target).exists());
        let asked = seen.lock().unwrap().clone();
        assert!(asked[0].contains("Cookie:") && !asked[1].contains("Cookie:"), "{asked:?}");

        // not a video, whatever the address says
        let rx = begin(format!("http://127.0.0.1:{port}/page.mp4"), "");
        assert!(matches!(rx.recv_timeout(wait), Ok(Note::Refused(7, Why::Failed))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
