//! Site controls: what the top bar's sheet says about the site in front, and what it can do about it. Only the panel
//! can ask (`BAR_CMDS`), and which site it is about always comes from the tab, never from the message.

use chrono::{NaiveDate, NaiveDateTime};
use serde_json::{json, Value};

use super::{rules, web, App, Host};

/// The host as it is shown and compared: no user name, no "www.".
fn host_name(url: &str) -> String {
    let h = rules::host_of(url);
    let h = h.rsplit('@').next().unwrap_or("");
    h.strip_prefix("www.").unwrap_or(h).to_string()
}

/// The day of a history entry (`state::now_human`).
fn day_of(time: &str) -> Option<NaiveDate> {
    NaiveDateTime::parse_from_str(time, "%d %b %Y, %I:%M %p").ok().map(|t| t.date())
}

impl<H: Host> App<H> {
    /// How many days ago the site in front was visited before this visit, or None when it never was.
    fn days_since_visit(&self, url: &str) -> Option<i64> {
        let host = host_name(url);
        // the newest entry is this visit itself
        let this = usize::from(self.state.history.first().is_some_and(|h| h.url == url));
        let before = self.state.history.iter().skip(this).find(|h| host_name(&h.url) == host)?;
        Some((chrono::Local::now().date_naive() - day_of(&before.time)?).num_days().max(0))
    }

    pub(super) fn site_info(&mut self) {
        let t = self.tabs.active();
        if !web(&t.url) {
            return;
        }
        let url = t.url.clone();
        let icon = self
            .icons
            .get(&t.id)
            .filter(|i| crate::passwords::site_origin(&url).as_deref() == Some(i.0.as_str()))
            .map(|i| i.2.clone())
            .unwrap_or_default();
        // a private tab says nothing about what was visited outside it
        let visited = if t.private { None } else { self.days_since_visit(&url) };
        let msg = json!({
            "type": "site", "url": url, "host": host_name(&url), "secure": url.starts_with("https://"),
            "icon": icon, "visited": visited,
        });
        self.send_panel(&msg.to_string());
        self.phone(json!({ "do": "siteCookies", "url": url }));
    }

    /// The phone has counted the cookies the site can see.
    pub(super) fn site_cookies(&mut self, v: &Value) {
        if v["url"].as_str() == Some(self.tabs.active().url.as_str()) {
            let n = v["n"].as_u64().unwrap_or(0);
            self.send_panel(&json!({ "type": "siteCookies", "n": n }).to_string());
        }
    }

    /// "Delete site data": the phone removes the cookies, then the page empties its own storage and loads again.
    pub(super) fn site_clear(&mut self) {
        let url = self.tabs.active().url.clone();
        if !web(&url) {
            return;
        }
        self.close_panel();
        self.phone(json!({ "do": "siteClear", "url": url }));
        self.send_bar(&json!({ "type": "do", "what": "clearSite" }).to_string());
    }

    /// "About this page": a search about the site, in a new tab. Only the site's name is sent.
    pub(super) fn site_about(&mut self) {
        let t = self.tabs.active();
        if !web(&t.url) {
            return;
        }
        let (query, private) = (format!("about {}", host_name(&t.url)), t.private);
        let before = self.tabs.active_id();
        if private {
            self.new_private_tab();
        } else {
            self.new_tab();
        }
        if self.tabs.active_id() != before {
            if let Some(url) = rules::search_url(&query, &self.state.settings.engine) {
                self.navigate(&url);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, bar, Log};
    use super::*;

    const SITE: &str = "https://www.site.test/a";

    fn asked(log: &Log) -> Vec<Value> {
        log.asks.borrow().iter().map(|s| serde_json::from_str(s).unwrap()).collect()
    }

    /// The messages of one kind that the panel was sent.
    fn panel(log: &Log, kind: &str) -> Vec<Value> {
        asked(log)
            .iter()
            .filter(|a| a["do"] == "panelJs")
            .filter_map(|a| {
                let js = a["js"].as_str()?;
                serde_json::from_str::<Value>(&js[js.find('{')?..=js.rfind('}')?]).ok()
            })
            .filter(|m| m["type"] == kind)
            .collect()
    }

    fn load(app: &mut App<Log>, url: &str) {
        app.on_page_load(true, url);
        app.on_page_load(false, url);
    }

    #[test]
    fn the_host_and_the_day_are_read() {
        assert_eq!(host_name("https://me@www.Example.org:8443/a?b#c"), "example.org:8443");
        assert_eq!(day_of("2 Jan 2027, 8:21 AM"), NaiveDate::from_ymd_opt(2027, 1, 2));
        assert_eq!(day_of("12 Dec 2026, 11:05 PM"), NaiveDate::from_ymd_opt(2026, 12, 12));
        assert_eq!(day_of(""), None);
    }

    #[test]
    fn the_sheet_is_about_the_site_in_front() {
        let (mut app, log) = app();
        load(&mut app, SITE);
        // a web page cannot ask for any of it, even with the bar's secret
        app.on_ipc(SITE, &bar("siteInfo", ""));
        app.on_ipc(SITE, &bar("siteClear", ""));
        assert!(panel(&log, "site").is_empty());
        assert!(!asked(&log).iter().any(|a| a["do"] == "siteClear"));
        app.say(SITE, &bar("siteInfo", ""));
        let m = panel(&log, "site").pop().unwrap();
        assert_eq!((m["host"].as_str(), m["secure"].as_bool(), m["visited"].as_i64()), (Some("site.test"), Some(true), None));
        assert_eq!(asked(&log).pop().unwrap(), json!({"do": "siteCookies", "url": SITE}));
        // the count is shown for the page it was asked about only
        app.on_android(&json!({"ev": "siteCookies", "url": "https://other.test/", "n": 9}).to_string());
        app.on_android(&json!({"ev": "siteCookies", "url": SITE, "n": 3}).to_string());
        assert_eq!(panel(&log, "siteCookies"), vec![json!({"type": "siteCookies", "n": 3})]);
        // an earlier visit today
        load(&mut app, "https://site.test/b");
        app.say(SITE, &bar("siteInfo", ""));
        assert_eq!(panel(&log, "site").pop().unwrap()["visited"].as_i64(), Some(0));
        // the site named in the message does not count: it is the tab's
        app.say(SITE, &bar("siteClear", ",\"url\":\"https://bank.test/\""));
        assert!(asked(&log).contains(&json!({"do": "siteClear", "url": "https://site.test/b"})));
        assert!(log.evals.borrow().last().unwrap().contains("clearSite"));
        // about this page: a search for the site's name, in a new tab
        let before = app.tabs.active_id();
        app.say(SITE, &bar("siteAbout", ""));
        assert_ne!(app.tabs.active_id(), before);
        assert!(log.loads.borrow().last().unwrap().contains("about+site.test"));
    }
}
