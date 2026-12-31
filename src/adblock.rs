//! The ad blocker's decision for the web view itself, shared by the computers (see netblock.rs and browser.rs) and
//! Android. On Android `AdBlock.java` asks before every request a page makes; on Windows netblock.rs does. So ads are
//! stopped before they are downloaded, including the ones written into the page or loaded inside frames, which the
//! script in the page (`ui/addons.js`) cannot stop. The lists are `ui/adhosts.txt` (public) and `ui/blocklist.txt` (ours).

use std::collections::HashSet;
use std::sync::{OnceLock, RwLock};

const HOSTS: &str = include_str!("../ui/adhosts.txt");
const CURATED: &str = include_str!("../ui/blocklist.txt");

/// The switches, as Settings and the menu have them now.
#[derive(Clone, Default)]
pub struct Switches {
    pub ads: bool,
    pub trackers: bool,
    pub popups: bool,
    /// Sites where the add-ons are paused (their subdomains too).
    pub off: Vec<String>,
}

#[derive(Default)]
struct Lists {
    hosts: HashSet<&'static str>,
    ads: HashSet<&'static str>,
    trackers: HashSet<&'static str>,
    popups: HashSet<&'static str>,
    /// (host, path, is a tracker): blocked on any page, the site's own included.
    paths: Vec<(&'static str, &'static str, bool)>,
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| {
        let mut l = Lists { hosts: entries(HOSTS).collect(), ..Lists::default() };
        let mut section = "[ads]";
        for line in entries(CURATED) {
            if line.starts_with('[') {
                section = line;
            } else if let Some(slash) = line.find('/') {
                l.paths.push((&line[..slash], &line[slash..], section == "[trackers]"));
            } else {
                match section {
                    "[trackers]" => l.trackers.insert(line),
                    "[popups]" => l.popups.insert(line),
                    _ => l.ads.insert(line),
                };
            }
        }
        l
    })
}

fn entries(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Is the name, or a domain above it, in the set?
fn listed(set: &HashSet<&str>, mut host: &str) -> bool {
    while host.contains('.') {
        if set.contains(host) {
            return true;
        }
        host = &host[host.find('.').unwrap_or(0) + 1..];
    }
    false
}

/// The part of a name that belongs to one owner: `news.example.co.uk` and `img.example.co.uk` are `example.co.uk`.
fn site(host: &str) -> &str {
    let dots: Vec<usize> = host.match_indices('.').map(|(i, _)| i).collect();
    let n = dots.len();
    if n < 2 {
        return host;
    }
    let second = &host[dots[n - 2] + 1..dots[n - 1]];
    let country = host.len() - dots[n - 1] - 1 == 2;
    let keep = if country && ["ac", "co", "com", "edu", "gov", "net", "org"].contains(&second) { 3 } else { 2 };
    if n < keep {
        host
    } else {
        &host[dots[n - keep] + 1..]
    }
}

/// (name, path) of a web address.
fn web(address: &str) -> Option<(String, String)> {
    let u = url::Url::parse(address).ok()?;
    if !matches!(u.scheme(), "http" | "https" | "ws" | "wss") {
        return None;
    }
    let host = u.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    Some((host, u.path().to_string()))
}

fn paused(off: &[String], page: &str) -> bool {
    off.iter().any(|o| page == o || page.strip_suffix(o.as_str()).is_some_and(|rest| rest.ends_with('.')))
}

/// Should this request of the page be stopped? `page` is the address the tab is at.
pub fn blocks_request(s: &Switches, address: &str, page: &str) -> bool {
    if !(s.ads || s.trackers) {
        return false;
    }
    let Some((host, path)) = web(address) else { return false };
    let page = web(page).map(|p| p.0).unwrap_or_default();
    // the browser's own pages, and the sites the person paused
    if host == "app.localhost" || page == "app.localhost" || paused(&s.off, &page) {
        return false;
    }
    let l = lists();
    let on_path = l.paths.iter().any(|(h, p, tracker)| {
        (if *tracker { s.trackers } else { s.ads })
            && (host == *h || host.strip_suffix(h).is_some_and(|rest| rest.ends_with('.')))
            && path.strip_prefix(p.trim_end_matches('/')).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    if on_path {
        return true;
    }
    // what comes from the same site as the page is the page's own business
    if !page.is_empty() && site(&host) == site(&page) {
        return false;
    }
    (s.ads && (listed(&l.ads, &host) || listed(&l.popups, &host) || listed(&l.hosts, &host)))
        || (s.trackers && listed(&l.trackers, &host))
}

/// Should a page be kept from taking the tab (or opening a window) to this address? Only the pop-up networks are stopped
/// outright. An address that is merely on the big list is stopped only when the page goes there by itself.
pub fn blocks_navigation(s: &Switches, address: &str, page: &str, by_itself: bool) -> bool {
    let Some((host, _)) = web(address) else { return false };
    let page = web(page).map(|p| p.0).unwrap_or_default();
    if page.is_empty() || page == "app.localhost" || paused(&s.off, &page) || site(&host) == site(&page) {
        return false;
    }
    let l = lists();
    (s.popups && (listed(&l.popups, &host) || ad_landing(address))) || (s.ads && by_itself && listed(&l.hosts, &host))
}

/// Ad networks as they name themselves in the address of the page an ad leads to.
const NETWORKS: [&str; 8] =
    ["exoclick", "popads", "popcash", "propellerads", "adsterra", "clickadu", "trafficjunky", "juicyads"];

/// Is this the landing page of an ad from a pop-up network? The address carries an ad number and the network's name.
fn ad_landing(address: &str) -> bool {
    let Ok(u) = url::Url::parse(address) else { return false };
    let numbered = u
        .query_pairs()
        .any(|(k, _)| ["ad_id", "zoneid", "zone_id", "campaignid", "campaign_id", "banner_id"].contains(&k.as_ref()));
    numbered
        && u.query_pairs().any(|(_, v)| {
            let v = v.to_ascii_lowercase();
            NETWORKS.iter().any(|n| v.contains(n))
        })
}

/// A page on a computer asks for a new window (a new tab) at this address. Should it be refused?
#[allow(dead_code)] // computers
pub fn blocked_popup(address: &str, page: &str) -> bool {
    current().read().is_ok_and(|s| blocks_navigation(&s, address, page, true))
}

/// A page on a computer takes its tab to this address. The computers cannot tell a click from a script, and an address
/// the person typed comes through here too, so only the pop-up networks' own serving addresses are refused.
#[allow(dead_code)] // computers
pub fn blocked_jump(address: &str, page: &str) -> bool {
    let serving = url::Url::parse(address).is_ok_and(|u| u.path() != "/" || u.query().is_some());
    serving && current().read().is_ok_and(|s| blocks_navigation(&s, address, page, false))
}

fn current() -> &'static RwLock<Switches> {
    static NOW: OnceLock<RwLock<Switches>> = OnceLock::new();
    NOW.get_or_init(RwLock::default)
}

/// Is there anything to stop on a page at this address? When there is not (the blockers are off, or paused on this
/// site), netblock.rs does not look at its requests at all.
#[allow(dead_code)] // netblock.rs on Windows
pub fn wanted(page: &str) -> bool {
    current().read().map_or(true, |s| filters(&s, page))
}

fn filters(s: &Switches, page: &str) -> bool {
    (s.ads || s.trackers) && web(page).map_or(true, |(host, _)| host != "app.localhost" && host != "rmpdf.localhost" && !paused(&s.off, &host))
}

/// The app says how the switches are set.
pub fn set(switches: Switches) {
    if let Ok(mut now) = current().write() {
        *now = switches;
    }
}

/// The question `AdBlock.java` asks, from the web view's own threads. `navigation` is for the page itself (not a
/// picture, script or frame on it).
#[allow(dead_code)] // Android, and netblock.rs on Windows
pub fn blocked(address: &str, page: &str, navigation: bool, by_itself: bool) -> bool {
    let Ok(s) = current().read() else { return false };
    if navigation {
        blocks_navigation(&s, address, page, by_itself)
    } else {
        blocks_request(&s, address, page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_only_looked_at_where_something_can_be_stopped() {
        let mut s = Switches { ads: true, off: vec!["erp.example.com".into()], ..Switches::default() };
        assert!(filters(&s, "https://news.example.org/story"));
        assert!(filters(&s, "about:blank"));
        assert!(!filters(&s, "https://erp.example.com/web"));
        assert!(!filters(&s, "https://a.erp.example.com/web"));
        assert!(!filters(&s, "http://app.localhost/settings"));
        s.ads = false;
        assert!(!filters(&s, "https://news.example.org/story"));
    }

    const PAGE: &str = "https://www.example-news.com.bd/story";

    fn all() -> Switches {
        Switches { ads: true, trackers: true, popups: true, off: vec![] }
    }

    #[test]
    fn ads_are_stopped_and_the_page_is_not() {
        let s = all();
        for ad in [
            "https://googleads.g.doubleclick.net/pagead/ads?x=1",
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://ib.adnxs.com/ut/v3",
            "https://cdn.popads.net/pop.js",
            "https://www.youtube.com/pagead/adview",
        ] {
            assert!(blocks_request(&s, ad, PAGE), "{ad}");
        }
        for fine in [
            "https://img.example-news.com.bd/photo.jpg",
            "https://www.google.com/recaptcha/api.js",
            "https://fonts.gstatic.com/s/a.woff2",
            "https://i.ytimg.com/vi/x/hq.jpg",
            "https://rr1---sn-abc.googlevideo.com/videoplayback?x=1",
            "https://cdnjs.cloudflare.com/ajax/libs/jquery/3.7.1/jquery.min.js",
            "https://accounts.google.com/gsi/client",
            "data:text/plain,hello",
            "http://app.localhost/newtab",
        ] {
            assert!(!blocks_request(&s, fine, PAGE), "{fine}");
        }
    }

    #[test]
    fn the_switches_and_paused_sites_are_obeyed() {
        let ad = "https://ad.doubleclick.net/x";
        assert!(!blocks_request(&Switches::default(), ad, PAGE));
        let off = Switches { off: vec!["example-news.com.bd".into()], ..all() };
        assert!(!blocks_request(&off, ad, PAGE));
        assert!(blocks_request(&off, ad, "https://other-example-news.com.bd.example.org/"));
        // visiting a listed site yourself: its own files still load
        assert!(!blocks_request(&all(), "https://cdn.popads.net/site.css", "https://www.popads.net/"));
    }

    #[test]
    fn pages_cannot_send_the_tab_to_a_pop_up_network() {
        let s = all();
        let pop = "https://www.popads.net/landing";
        assert!(blocks_navigation(&s, pop, PAGE, false));
        assert!(!blocks_navigation(&Switches { popups: false, ads: false, ..all() }, pop, PAGE, true));
        // a link the person taps still works, even to an address on the big list
        assert!(!blocks_navigation(&s, "https://ad.doubleclick.net/ddm/clk/1", PAGE, false));
        assert!(blocks_navigation(&s, "https://ad.doubleclick.net/ddm/clk/1", PAGE, true));
        assert!(!blocks_navigation(&s, "https://en.wikipedia.org/", PAGE, true));
    }

    #[test]
    fn ads_that_open_in_a_new_tab_are_refused() {
        let s = all();
        for pop in [
            "https://tgp1.landing.test/tgp1?ad_id=827112_FREE&ata=InternalMobEXO&atc=MP4_Exoclick_827112",
            "https://s.pemsrv.com/v1/link.php?zone=1",
            "https://syndication.realsrv.com/splash.php?idzone=1",
            "https://a.magsrv.com/x?y=1",
        ] {
            assert!(blocks_navigation(&s, pop, PAGE, true), "{pop}");
        }
        for fine in [
            "https://www.google.com/search?q=exoclick",
            "https://shop.test/item?ad_id=5&from=newsletter",
            "https://en.wikipedia.org/wiki/ExoClick",
        ] {
            assert!(!blocks_navigation(&s, fine, PAGE, true), "{fine}");
        }
    }

    #[test]
    fn names_are_compared_by_owner() {
        assert_eq!(site("a.b.example.co.uk"), "example.co.uk");
        assert_eq!(site("img.example.com"), "example.com");
        assert_eq!(site("example.com.bd"), "example.com.bd");
        assert_eq!(site("localhost"), "localhost");
    }
}
