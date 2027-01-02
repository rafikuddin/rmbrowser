//! Accessibility: how large pages are shown. One zoom for every site, and a zoom of its own for a site (set with the zoom
//! row of the menu). The zoom of a site set in a private tab is kept in memory only.

use std::collections::BTreeMap;

use super::{rules, web, App, Host};
use crate::state;

/// The steps of the slider and of the menu's buttons (pages.html has the same list).
pub const ZOOM_STEPS: [u32; 12] = [50, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];
/// How many sites can have a zoom of their own.
const MOST: usize = 500;

/// The step above (`up`) or below a zoom.
fn next_step(zoom: u32, up: bool) -> u32 {
    let found = if up {
        ZOOM_STEPS.iter().copied().find(|z| *z > zoom)
    } else {
        ZOOM_STEPS.iter().rev().copied().find(|z| *z < zoom)
    };
    found.unwrap_or(zoom)
}

impl<H: Host> App<H> {
    /// The site of the page in front, as the add-ons script names it (no "www.", no port).
    fn zoom_host(&self) -> Option<String> {
        let url = &self.tabs.active().url;
        if !web(url) {
            return None;
        }
        state::clean_site(rules::host_of(url).split(':').next().unwrap_or(""))
    }

    /// The sites with a zoom of their own, as the tab in front sees them.
    pub(super) fn site_zooms(&self) -> BTreeMap<String, u32> {
        let mut all = self.state.settings.site_zoom.clone();
        if self.tabs.active().private {
            all.extend(self.private_zoom.clone());
        }
        all
    }

    /// The zoom of the page in front, or None for a page that is not a web page.
    pub(super) fn page_zoom_here(&self) -> Option<u32> {
        let host = self.zoom_host()?;
        Some(self.site_zooms().get(&host).copied().unwrap_or(self.state.settings.page_zoom))
    }

    /// The menu's − and +.
    pub(super) fn zoom_site(&mut self, up: bool) {
        let (Some(host), Some(now)) = (self.zoom_host(), self.page_zoom_here()) else { return };
        let zoom = next_step(now, up);
        if self.tabs.active().private {
            self.private_zoom.insert(host, zoom);
        } else if zoom == self.state.settings.page_zoom {
            // the same as every other site: nothing to remember
            self.state.settings.site_zoom.remove(&host);
            self.state.save();
        } else if self.state.settings.site_zoom.len() < MOST || self.state.settings.site_zoom.contains_key(&host) {
            self.state.settings.site_zoom.insert(host, zoom);
            self.state.save();
        }
        self.push_addons();
        self.push_bar();
    }

    /// Settings, Accessibility, Saved zoom for sites: one of them is forgotten.
    pub(super) fn zoom_forget(&mut self, site: &str) {
        if self.state.settings.site_zoom.remove(site).is_some() {
            self.state.save();
        }
        self.push_state();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, bar, Log, WEB};
    use super::*;

    const SITE: &str = "https://www.site.test/a";

    fn load(app: &mut App<Log>, url: &str) {
        app.on_page_load(true, url);
        app.on_page_load(false, url);
    }

    #[test]
    fn the_steps() {
        assert_eq!((next_step(100, true), next_step(100, false)), (110, 90));
        assert_eq!((next_step(85, true), next_step(85, false)), (90, 80));
        assert_eq!((next_step(300, true), next_step(50, false)), (300, 50));
    }

    #[test]
    fn a_site_has_its_own_zoom() {
        let (mut app, log) = app();
        load(&mut app, SITE);
        // a web page cannot change it, even with the bar's secret
        app.on_ipc(SITE, &bar("zoomSite", ",\"step\":1"));
        assert!(app.state.settings.site_zoom.is_empty());
        app.say(SITE, &bar("zoomSite", ",\"step\":1"));
        app.say(SITE, &bar("zoomSite", ",\"step\":1"));
        assert_eq!(app.state.settings.site_zoom.get("site.test"), Some(&125));
        assert!(app.addon_cfg().contains("\"sites\":{\"site.test\":125}"));
        assert!(log.evals.borrow().iter().rev().any(|js| js.contains("\"site.test\":125")));
        // other sites keep the zoom for every site
        load(&mut app, WEB);
        assert_eq!(app.page_zoom_here(), Some(100));
        load(&mut app, SITE);
        assert_eq!(app.page_zoom_here(), Some(125));
        // back to the zoom for every site: forgotten
        app.say(SITE, &bar("zoomSite", ",\"step\":-1"));
        app.say(SITE, &bar("zoomSite", ",\"step\":-1"));
        assert!(app.state.settings.site_zoom.is_empty());
        // Settings can forget one, a web page cannot
        app.say(SITE, &bar("zoomSite", ",\"step\":1"));
        app.say(WEB, "{\"cmd\":\"zoomReset\",\"site\":\"site.test\"}");
        assert_eq!(app.state.settings.site_zoom.len(), 1);
        app.say("http://app.localhost/settings", "{\"cmd\":\"zoomReset\",\"site\":\"site.test\"}");
        assert!(app.state.settings.site_zoom.is_empty());
    }

    #[test]
    fn a_private_tab_remembers_nothing() {
        let (mut app, _) = app();
        app.say(WEB, &bar("newPrivateTab", ""));
        load(&mut app, SITE);
        app.say(SITE, &bar("zoomSite", ",\"step\":1"));
        assert_eq!(app.page_zoom_here(), Some(110));
        assert!(app.state.settings.site_zoom.is_empty());
    }

    #[test]
    fn settings_have_no_top_bar() {
        let (mut app, log) = app();
        let last = |log: &Log| -> Option<bool> {
            log.asks
                .borrow()
                .iter()
                .rev()
                .filter_map(|a| serde_json::from_str::<serde_json::Value>(a).ok())
                .find(|a| a["do"] == "toolbar")
                .and_then(|a| a["hide"].as_bool())
        };
        for page in ["settings", "settings#accessibility", "passwords", "addresses"] {
            app.on_page_load(true, &rules::internal(page));
            assert_eq!(last(&log), Some(true), "{page}");
        }
        for url in [SITE, "http://app.localhost/history", "http://app.localhost/newtab"] {
            app.on_page_load(true, url);
            assert_eq!(last(&log), Some(false), "{url}");
        }
    }
}
