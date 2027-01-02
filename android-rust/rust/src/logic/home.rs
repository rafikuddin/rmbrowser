//! The logos of the sites in the shortcuts of the phone's start page. A logo is kept when a page of the site was open in
//! an ordinary tab, and shown only while the site is in the history or the bookmarks, so clearing those forgets it.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use super::{rules, App, Host};

const MOST: usize = 48;
/// The longest picture that is kept (the whole list goes to the start page with everything else it shows).
const LONGEST: usize = 24_000;

pub(super) type SiteIcons = BTreeMap<String, String>;

/// The name a shortcut goes by, as the page works it out: no port, no "www.".
fn site_name(url: &str) -> String {
    let host = rules::host_of(url);
    let host = host.rsplit('@').next().unwrap_or("");
    let host = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

fn file() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("rm-browser").join("site-icons.json")
}

pub(super) fn load() -> SiteIcons {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save(icons: &SiteIcons) {
    let path = file();
    if let (Some(dir), Ok(json)) = (path.parent(), serde_json::to_string(icons)) {
        let _ = std::fs::create_dir_all(dir);
        let half = path.with_extension("tmp");
        if std::fs::write(&half, json).is_ok() {
            let _ = std::fs::rename(&half, &path);
        }
    }
}

impl<H: Host> App<H> {
    /// The sites the history and the bookmarks still speak of.
    fn known_sites(&self) -> HashSet<String> {
        let history = self.state.history.iter().map(|h| site_name(&h.url));
        history.chain(self.state.bookmarks.iter().map(|b| site_name(&b.url))).collect()
    }

    /// A tab's logo has arrived.
    pub(super) fn keep_site_icon(&mut self, tab: u32, icon: &str) {
        let Some(t) = self.tabs.get(tab) else { return };
        if t.private || !super::web(&t.url) || icon.len() > LONGEST || !icon.starts_with("data:image/") {
            return;
        }
        let name = site_name(&t.url);
        if name.is_empty() || self.site_icons.get(&name).is_some_and(|i| i == icon) {
            return;
        }
        let known = self.known_sites();
        self.site_icons.retain(|k, _| known.contains(k));
        while self.site_icons.len() >= MOST && !self.site_icons.contains_key(&name) {
            self.site_icons.pop_first();
        }
        self.site_icons.insert(name, icon.to_string());
        save(&self.site_icons);
        self.refresh_page();
    }

    /// After history was cleared: logos of sites that are no longer spoken of go too.
    pub(super) fn forget_site_icons(&mut self) {
        let known = self.known_sites();
        self.site_icons.retain(|k, _| known.contains(k));
        save(&self.site_icons);
    }

    /// What the start page is given.
    pub(super) fn shown_site_icons(&self) -> serde_json::Value {
        let known = self.known_sites();
        let shown: BTreeMap<&String, &String> = self.site_icons.iter().filter(|(k, _)| known.contains(*k)).collect();
        serde_json::to_value(shown).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, WEB};
    use super::*;

    fn on_web<H: Host>(app: &mut App<H>, url: &str) {
        app.navigate(url);
        app.on_page_load(true, url);
    }

    const ICON: &str = "data:image/png;base64,AA";

    #[test]
    fn a_name_has_no_port_and_no_www() {
        assert_eq!(site_name("https://www.Example.com:8443/a?b"), "example.com");
        assert_eq!(site_name("http://user@news.example.org/"), "news.example.org");
    }

    #[test]
    fn logos_are_kept_for_ordinary_tabs_and_forgotten_with_the_history() {
        let (mut app, _log) = app();
        on_web(&mut app, WEB);
        app.on_page_load(false, WEB);
        let tab = app.tabs.active_id();
        app.keep_site_icon(tab, ICON);
        let name = site_name(WEB);
        assert_eq!(app.shown_site_icons()[&name], ICON);
        app.state.history.clear();
        app.state.bookmarks.clear();
        app.forget_site_icons();
        assert!(app.site_icons.get(&name).is_none());

        app.on_bar("newPrivateTab", &serde_json::json!({}));
        on_web(&mut app, "https://private.example.net/");
        app.keep_site_icon(app.tabs.active_id(), ICON);
        assert!(app.site_icons.get("private.example.net").is_none());
    }
}
