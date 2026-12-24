//! The search engine's suggestions in the address bar. What may be asked and how an answer is read is in the computer
//! program's `suggest.rs`; this file asks from a thread of its own and hands the list to the bar.

use super::backup::Done;
use super::{App, Host};
use crate::suggest;
use serde_json::json;
use std::io::Read;
use std::time::Duration;

/// Asks a search engine. Only the addresses `suggest::allowed` lets through, no redirects, no cookies, a few seconds at
/// most and at most 64 KB of answer.
fn get(url: &str) -> Result<String, String> {
    const MAX_BYTES: u64 = 64 * 1024;
    if !suggest::allowed(url) {
        return Err("not a suggestion address".to_string());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout(Duration::from_secs(5))
        .redirects(0)
        .user_agent("Mozilla/5.0 (compatible; RMBrowser)")
        .build();
    let r = agent.get(url).set("Accept", "application/json,*/*").call().map_err(|_| "no answer".to_string())?;
    if r.status() != 200 {
        return Err("no suggestions".to_string());
    }
    let mut body = Vec::new();
    r.into_reader().take(MAX_BYTES + 1).read_to_end(&mut body).map_err(|_| "unreadable answer".to_string())?;
    if body.len() as u64 > MAX_BYTES {
        return Err("too much".to_string());
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

impl<H: Host> App<H> {
    /// What is in the address bar now. Nothing is sent from private tabs, for web addresses or with the switch off.
    pub(super) fn typed(&mut self, text: &str) {
        self.suggest_seq = self.suggest_seq.wrapping_add(1);
        let typed = text.trim().to_string();
        let private = self.tabs.active().private;
        if !suggest::wants_network(&typed, private, self.state.settings.suggest_search) {
            return;
        }
        let seq = self.suggest_seq;
        let engine = self.state.settings.engine.clone();
        self.host.spawn(Box::new(move |report: &dyn Fn(Done)| {
            let list = suggest::fetch(get, &engine, &typed);
            if !list.is_empty() {
                report(Done::Suggest { seq, typed, list });
            }
        }));
    }

    /// An answer. It is dropped if something else has been typed since.
    pub(super) fn on_suggest(&mut self, seq: u32, typed: &str, list: &[String]) {
        if seq != self.suggest_seq || self.tabs.active().private || !self.state.settings.suggest_search {
            return;
        }
        let msg = json!({"type": "suggest", "q": typed, "list": list});
        // a line or paragraph separator would end the line of script that carries the message
        let msg = msg.to_string().replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
        self.send_bar(&msg);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, bar, WEB};
    use super::*;

    #[test]
    fn typing_asks_the_search_engine_and_the_answer_goes_to_the_bar() {
        let (mut app, log) = app();
        app.on_ipc(WEB, &bar("typed", ",\"text\":\"jugantor\""));
        assert_eq!(log.jobs.borrow().len(), 1);
        let seq = app.suggest_seq;
        let answer = |seq| Done::Suggest { seq, typed: "jugantor".into(), list: vec!["jugantor epaper".into()] };
        app.on_done(answer(seq));
        let shown = log.evals.borrow().last().unwrap().clone();
        assert!(shown.contains("\"type\":\"suggest\"") && shown.contains("jugantor epaper"), "{shown}");
        // something else has been typed since: the late answer is dropped
        app.on_ipc(WEB, &bar("typed", ",\"text\":\"jugantor e\""));
        let n = log.evals.borrow().len();
        app.on_done(answer(seq));
        assert_eq!(log.evals.borrow().len(), n);
    }

    #[test]
    fn nothing_is_sent_for_addresses_private_tabs_or_with_the_switch_off() {
        let (mut app, log) = app();
        for text in ["jugantor.com", "https://example.com/x", "me@example.com", ""] {
            app.on_ipc(WEB, &bar("typed", &format!(",\"text\":\"{text}\"")));
        }
        app.state.settings.suggest_search = false;
        app.on_ipc(WEB, &bar("typed", ",\"text\":\"jugantor\""));
        app.state.settings.suggest_search = true;
        app.on_ipc(WEB, &bar("newPrivateTab", ""));
        app.on_ipc(WEB, &bar("typed", ",\"text\":\"jugantor\""));
        // a web page without the secret of this run cannot make the app send anything
        app.on_ipc(WEB, r#"{"cmd":"typed","text":"jugantor"}"#);
        assert_eq!(log.jobs.borrow().len(), 0);
    }
}
