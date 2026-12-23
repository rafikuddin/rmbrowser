//! Site settings on a computer: what a website may use. The rules are here; `permissions.rs` is what asks the web view.
//! (The phone has the same rules for location, camera and microphone in android-rust/rust/src/logic/device.rs.)

use std::collections::BTreeMap;

use crate::state::{clean_site, Settings};

/// The things a website can ask for, in the order the pages list them.
pub const PERMS: [&str; 4] = ["location", "camera", "microphone", "notifications"];
pub const LOCATION: usize = 0;
pub const CAMERA: usize = 1;
pub const MICROPHONE: usize = 2;
pub const NOTIFICATIONS: usize = 3;

const ASK: u8 = 0;
const ALLOW: u8 = 1;
const BLOCK: u8 = 2;
const MAX_SITES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Deny,
    /// The person is asked.
    Ask,
}

/// A copy of the choices for the web views' permission callbacks, which cannot reach the browser's settings.
#[derive(Default, Clone)]
pub struct Rules {
    sites: BTreeMap<String, [u8; 4]>,
    blocked: [bool; 4],
}

/// The site a choice is kept under, or None for a page that never gets anything: only https pages (and pages of this
/// computer, for people who make websites) may use these.
pub fn site_of(address: &str) -> Option<String> {
    let u = url::Url::parse(address).ok()?;
    let host = u.host_str()?;
    let local = matches!(host, "localhost" | "127.0.0.1");
    match u.scheme() {
        "https" => {}
        "http" if local => {}
        _ => return None,
    }
    clean_site(host)
}

fn default_blocked(s: &Settings) -> [bool; 4] {
    [&s.perm_location, &s.perm_camera, &s.perm_microphone, &s.perm_notifications].map(|v| v == "block")
}

impl Rules {
    pub fn from(s: &Settings) -> Self {
        let mut sites: BTreeMap<String, [u8; 4]> = BTreeMap::new();
        for (site, p) in &s.site_perms {
            let e = sites.entry(site.clone()).or_insert([ASK; 4]);
            e[..3].copy_from_slice(p);
        }
        for (site, v) in &s.site_notif {
            sites.entry(site.clone()).or_insert([ASK; 4])[NOTIFICATIONS] = *v;
        }
        Rules { sites, blocked: default_blocked(s) }
    }

    /// What happens when the page at `page` (the address in the tab) is asked by `origin` for `perm`. The site's choice
    /// counts first, then what every site without one gets.
    pub fn verdict(&self, page: &str, origin: &str, perm: usize) -> Verdict {
        let site = match (site_of(page), site_of(origin)) {
            (Some(site), Some(_)) => site,
            _ => return Verdict::Deny,
        };
        match self.sites.get(&site).map(|p| p[perm]).unwrap_or(ASK) {
            ALLOW => Verdict::Allow,
            BLOCK => Verdict::Deny,
            _ if self.blocked[perm] => Verdict::Deny,
            _ => Verdict::Ask,
        }
    }

    /// One answer for a page that asks for several things at once: a single "no" refuses all of it.
    pub fn verdict_all(&self, page: &str, origin: &str, perms: &[usize]) -> Verdict {
        let all: Vec<Verdict> = perms.iter().map(|p| self.verdict(page, origin, *p)).collect();
        if all.is_empty() || all.contains(&Verdict::Deny) {
            Verdict::Deny
        } else if all.contains(&Verdict::Ask) {
            Verdict::Ask
        } else {
            Verdict::Allow
        }
    }
}

/// Keeps a site's choice: 0 ask, 1 allow, 2 block. A site with nothing but "ask" is not listed.
pub fn set_choice(s: &mut Settings, site: &str, perm: usize, value: u8) {
    let Some(site) = clean_site(site) else { return };
    if value > BLOCK || perm >= PERMS.len() {
        return;
    }
    if perm == NOTIFICATIONS {
        if value == ASK {
            s.site_notif.remove(&site);
        } else if s.site_notif.contains_key(&site) || s.site_notif.len() < MAX_SITES {
            s.site_notif.insert(site, value);
        }
        return;
    }
    if !s.site_perms.contains_key(&site) && (value == ASK || s.site_perms.len() >= MAX_SITES) {
        return;
    }
    let e = s.site_perms.entry(site.clone()).or_insert([ASK; 3]);
    e[perm] = value;
    if *e == [ASK; 3] {
        s.site_perms.remove(&site);
    }
}

/// "use your camera and your microphone", for the question.
pub fn wants(perms: &[usize]) -> String {
    let words: Vec<&str> = perms
        .iter()
        .map(|p| match *p {
            LOCATION => "know your location",
            CAMERA => "use your camera",
            MICROPHONE => "use your microphone",
            _ => "send you notifications",
        })
        .collect();
    words.join(" and ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://www.example.com/a";

    #[test]
    fn only_secure_pages_get_anything() {
        assert_eq!(site_of(PAGE).as_deref(), Some("example.com"));
        assert_eq!(site_of("http://localhost:8000/x").as_deref(), Some("localhost"));
        assert_eq!(site_of("http://example.com/"), None);
        assert_eq!(site_of("file:///tmp/a.html"), None);
        let r = Rules::from(&Settings::default());
        assert_eq!(r.verdict(PAGE, PAGE, CAMERA), Verdict::Ask);
        assert_eq!(r.verdict("http://example.com/", PAGE, CAMERA), Verdict::Deny);
        assert_eq!(r.verdict(PAGE, "http://ads.test/", CAMERA), Verdict::Deny);
    }

    #[test]
    fn a_choice_for_a_site_beats_the_default() {
        let mut s = Settings::default();
        set_choice(&mut s, "Example.com", CAMERA, ALLOW);
        set_choice(&mut s, "example.com", NOTIFICATIONS, BLOCK);
        s.perm_camera = "block".into();
        s.perm_microphone = "block".into();
        let r = Rules::from(&s);
        assert_eq!(r.verdict(PAGE, PAGE, CAMERA), Verdict::Allow);
        assert_eq!(r.verdict(PAGE, PAGE, MICROPHONE), Verdict::Deny);
        assert_eq!(r.verdict(PAGE, PAGE, NOTIFICATIONS), Verdict::Deny);
        assert_eq!(r.verdict("https://other.org/", "https://other.org/", CAMERA), Verdict::Deny);
        assert_eq!(r.verdict_all(PAGE, PAGE, &[CAMERA, MICROPHONE]), Verdict::Deny);
        assert_eq!(r.verdict_all(PAGE, PAGE, &[CAMERA, LOCATION]), Verdict::Ask);
        assert_eq!(r.verdict_all(PAGE, PAGE, &[CAMERA]), Verdict::Allow);
        assert_eq!(r.verdict_all(PAGE, PAGE, &[]), Verdict::Deny);
    }

    #[test]
    fn back_to_ask_takes_a_site_off_the_list() {
        let mut s = Settings::default();
        set_choice(&mut s, "example.com", LOCATION, BLOCK);
        set_choice(&mut s, "example.com", NOTIFICATIONS, ALLOW);
        set_choice(&mut s, "example.com", LOCATION, ASK);
        set_choice(&mut s, "example.com", NOTIFICATIONS, ASK);
        assert!(s.site_perms.is_empty() && s.site_notif.is_empty());
        set_choice(&mut s, "not a site", CAMERA, ALLOW);
        set_choice(&mut s, "example.com", 9, ALLOW);
        set_choice(&mut s, "example.com", CAMERA, 7);
        assert!(s.site_perms.is_empty());
    }

    #[test]
    fn saved_settings_from_before_still_load() {
        let s: Settings = serde_json::from_str(r#"{"site_perms":{"a.com":[1,0,2]}}"#).unwrap();
        assert!(s.site_notif.is_empty());
        assert_eq!(s.perm_notifications, "ask");
        assert_eq!(Rules::from(&s).verdict("https://a.com/", "https://a.com/", LOCATION), Verdict::Allow);
    }
}
