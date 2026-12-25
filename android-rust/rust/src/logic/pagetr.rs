//! "Translate" and "Desktop site" for the page in front.
//!
//! Translating changes the text of the page where it is, like on computers: `ui/pagetr.js` is put into the page when a
//! translation is asked for, hands over the text in batches, and the app asks Google from a thread of its own.

use super::backup::Done;
use super::{web, App, Host};
use crate::{rules, translate};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const PAGETR_JS: &str = include_str!("../../../../ui/pagetr.js");

fn google_get(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (compatible; RMBrowser)")
        .build();
    match agent.get(url).call() {
        Ok(r) => r.into_string().map_err(|_| "Google Translate sent an answer that could not be read.".to_string()),
        Err(ureq::Error::Status(429, _)) | Err(ureq::Error::Status(503, _)) => {
            Err("Google is limiting translation for now. Try again in a little while.".to_string())
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("Google Translate said no (error {code}).")),
        Err(_) => Err("Could not reach Google Translate. Check the connection.".to_string()),
    }
}

impl<H: Host> App<H> {
    /// Is the page in front translated (or being translated)?
    pub(super) fn translated(&self) -> bool {
        matches!(self.tr.phase, translate::Phase::Working | translate::Phase::Done)
            || rules::original_of(&self.tabs.active().url).is_some()
    }

    /// The page is going away: what was known about its translation goes too, and late answers are dropped.
    pub(super) fn forget_translation(&mut self) {
        let run = self.tr.run.wrapping_add(1);
        self.tr = translate::TabTr::default();
        self.tr.run = run;
    }

    /// Translates the page in front into `code`, in place.
    pub(super) fn translate_page(&mut self, code: &str) {
        let url = self.tabs.active().url.clone();
        let Some(to) = translate::google_code(code).map(|_| translate::base(code)) else {
            self.toast("That language is not on the list.");
            return;
        };
        if !web(&url) {
            self.toast("Only web pages can be translated.");
            return;
        }
        if !translate::can_translate(&url) {
            self.toast("Only pages on the public web can be translated.");
            return;
        }
        let run = self.tr.start(&to);
        let to = rules::json_string(&to);
        // the script does nothing the second time it is put into a page, so it always goes in with the start
        self.host.eval(&format!("{PAGETR_JS}\n;window.__rmTr&&window.__rmTr.start({run},{to});"));
        self.toast("Translating\u{2026}");
        self.push_bar();
    }

    /// The page as it was.
    pub(super) fn show_original(&mut self) {
        if matches!(self.tr.phase, translate::Phase::Working | translate::Phase::Done) {
            let run = self.tr.restore();
            self.host.eval(&format!("window.__rmTr&&window.__rmTr.restore({run})"));
            self.push_bar();
            return;
        }
        // a page opened through Google's translation address by an earlier version
        match rules::original_of(&self.tabs.active().url) {
            Some(o) => self.navigate(&o),
            None => self.toast("This page is not a translated page."),
        }
    }

    /// "rmtx:" (text to translate). Only taken while a translation the person asked for is going on, and only as much as
    /// the page's budget allows: a page can write such a message itself.
    pub(super) fn on_tr_text(&mut self, text: &str) {
        if text.len() > translate::MAX_MESSAGE * 4 {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let Some(pid) = v["pid"].as_str().and_then(translate::clean_pid) else { return };
        let run = v["run"].as_u64().unwrap_or(0) as u32;
        let id = v["id"].as_u64().unwrap_or(0) as u32;
        let Some(list) = v["q"].as_array() else { return };
        let lines: Vec<String> = list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        if lines.len() != list.len() {
            return;
        }
        self.tr.adopt(&pid);
        if !self.tr.accepts(&pid, run) {
            return;
        }
        if translate::check_batch(&lines).is_err() {
            self.on_translate_failed(run, "This page sent text that cannot be translated.");
            return;
        }
        if !self.tr.spend(translate::batch_chars(&lines)) {
            // too much text on this page: what is translated stays, and no more is sent
            self.host.eval(&format!("window.__rmTr&&window.__rmTr.skip({run})"));
            return;
        }
        let source = translate::source_code(&self.tr.lang);
        let target = translate::google_code(&self.tr.target).unwrap_or_else(|| "en".to_string());
        self.host.spawn(Box::new(move |report: &dyn Fn(Done)| {
            let deadline = Instant::now() + Duration::from_secs(25);
            let mut get = |url: &str| google_get(url);
            report(match translate::translate_batch(&lines, &source, &target, &mut get, deadline) {
                Ok(out) => Done::Translated { run, id, out },
                Err(error) => Done::TranslateFailed { run, error },
            });
        }));
    }

    /// "rmts:" (the script has nothing left to send).
    pub(super) fn on_tr_status(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let Some(pid) = v["pid"].as_str().and_then(translate::clean_pid) else { return };
        let run = v["run"].as_u64().unwrap_or(0) as u32;
        if v["s"].as_str() == Some("idle") && self.tr.finished(&pid, run) {
            self.toast("Page translated. The menu has Show original.");
        }
    }

    pub(super) fn on_translated(&mut self, run: u32, id: u32, out: &[String]) {
        if self.tr.run != run || !matches!(self.tr.phase, translate::Phase::Working | translate::Phase::Done) {
            return;
        }
        let out = json!(out).to_string();
        self.host.eval(&format!("window.__rmTr&&window.__rmTr.done({run},{id},{out})"));
    }

    /// Translating did not work: the page goes back to the way it was.
    pub(super) fn on_translate_failed(&mut self, run: u32, error: &str) {
        if self.tr.failed(run, error) {
            self.host.eval(&format!("window.__rmTr&&window.__rmTr.fail({run})"));
            self.toast(error);
            self.push_bar();
        }
    }

    /// Tells the phone which kind of page the tab in front asks for. It has to be said before the page is loaded.
    pub(super) fn show_desktop(&mut self) {
        let on = self.tabs.active().desktop;
        if on != self.desktop_on {
            self.desktop_on = on;
            self.phone(json!({"do": "desktop", "on": on}));
        }
    }
}
