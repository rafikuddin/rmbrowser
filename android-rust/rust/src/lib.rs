//! RM Browser for Android, written in Rust.
//!
//! One web view fills the screen. The address bar, the tab list and the menu are drawn into every page by
//! `ui/phone-bar.js`; the browser's own pages (new tab, settings, history, ...) are the same `ui/pages.html` the other
//! versions use. This crate keeps the tabs, the history, the bookmarks and the settings and answers the messages of
//! those pages.
//!
//! * `rules`: addresses and the list of tabs (only `std`)
//! * `logic`: what happens when a page or the bar sends a message (no Android in it: it is tested on a computer)
//! * `app`: the window, the web view and the event loop (Android only)
//!
//! `state`, `translate`, `passwords`, `vault`, `oauth`, `cloud`, `update`, `suggest` and `textutil` are the files of the desktop program, used as they are.

#![allow(dead_code)]

// what the ad blocker stops (the computers use it too)
#[path = "../../../src/adblock.rs"]
mod adblock;
mod logic;
mod rules;

#[path = "../../../src/cloud.rs"]
mod cloud;
#[path = "../../../src/oauth.rs"]
mod oauth;
#[path = "../../../src/passwords.rs"]
mod passwords;
#[path = "../../../src/secrets.rs"]
mod secrets;
#[path = "../../../src/state.rs"]
mod state;
// the list of search suggestions under the address bar: what may be asked, and how the answers are read
#[path = "../../../src/suggest.rs"]
mod suggest;
#[path = "../../../src/textutil.rs"]
mod textutil;
mod token_store;
#[path = "../../../src/translate.rs"]
mod translate;
#[path = "../../../src/update.rs"]
mod update;
// what the Download button on a video asks for (see ui/video.js)
#[path = "../../../src/videolink.rs"]
mod videolink;
// videos that stream in pieces, and fetching them (the computers' downloader; only parts of it are used here)
#[path = "../../../src/ask.rs"]
mod ask;
#[path = "../../../src/favicon.rs"]
mod favicon;
#[path = "../../../src/hls.rs"]
mod hls;
#[allow(dead_code)]
#[path = "../../../src/video.rs"]
mod video;

#[path = "../../../src/vault.rs"]
mod vault;
mod vault_key;

#[cfg(target_os = "android")]
mod app;
