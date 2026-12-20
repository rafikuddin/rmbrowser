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
//! `state`, `proxy` and `translate` are the files of the desktop program, used as they are.

#![allow(dead_code)]

mod logic;
mod rules;

#[path = "../../../src/proxy.rs"]
mod proxy;
#[path = "../../../src/state.rs"]
mod state;
#[path = "../../../src/translate.rs"]
mod translate;

#[cfg(target_os = "android")]
mod app;
