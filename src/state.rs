//! Everything the browser remembers, saved as JSON in the user's data folder.

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryItem {
    pub title: String,
    pub url: String,
    pub time: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DownloadItem {
    pub name: String,
    pub time: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub theme: String,  // "System" | "Light" | "Dark"
    pub engine: String, // "DuckDuckGo" | "Bing" | "Ecosia"
    pub show_bookmarks_bar: bool,
    pub https_only: bool,
    pub block_trackers: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "System".into(),
            engine: "DuckDuckGo".into(),
            show_bookmarks_bar: true,
            https_only: true,
            block_trackers: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct BackupItems {
    pub bookmarks: bool,
    pub history: bool,
    pub tabs: bool,
    pub settings: bool,
}

impl Default for BackupItems {
    fn default() -> Self {
        Self { bookmarks: true, history: false, tabs: true, settings: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct BackupCfg {
    pub provider: Option<String>, // "Google Drive" | "OneDrive"
    pub account: Option<String>,
    pub last_backup: Option<String>,
    pub items: BackupItems,
    pub frequency: String, // "Off" | "Daily" | "Weekly" | "On every change"
    pub wifi_only: bool,
}

impl Default for BackupCfg {
    fn default() -> Self {
        Self {
            provider: None,
            account: None,
            last_backup: None,
            items: BackupItems::default(),
            frequency: "Daily".into(),
            wifi_only: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct UpdateCfg {
    pub auto: bool,         // download new versions in the background
    pub idle_restart: bool, // restart by itself to finish an update while you are away
    pub last_check: Option<String>,
}

impl Default for UpdateCfg {
    fn default() -> Self {
        Self { auto: true, idle_restart: false, last_check: None }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State {
    pub device_id: String,
    pub device_name: String,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryItem>,
    pub downloads: Vec<DownloadItem>,
    pub settings: Settings,
    pub backup: BackupCfg,
    pub updates: UpdateCfg,
    /// Tabs to open again on the next start (set just before a restart to finish an update).
    pub restore_tabs: Vec<String>,
}

fn path() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("rm-browser").join("state.json")
}

pub fn now_human() -> String {
    chrono::Local::now().format("%-d %b %Y, %-I:%M %p").to_string()
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

impl State {
    /// Returns the saved state and whether this is the first launch.
    pub fn load() -> (State, bool) {
        let saved = fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str::<State>(&s).ok());
        let first_run = saved.is_none();
        let mut st = saved.unwrap_or_default();
        if st.device_id.is_empty() {
            st.device_id = format!("{:08x}", rand::random::<u32>());
        }
        if st.device_name.is_empty() {
            st.device_name = std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "This device".into());
        }
        (st, first_run)
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, json);
        }
    }

    pub fn push_history(&mut self, url: &str, title: &str) {
        if self.history.first().map(|h| h.url == url).unwrap_or(false) {
            return;
        }
        self.history.insert(0, HistoryItem { title: title.into(), url: url.into(), time: now_human() });
        self.history.truncate(500);
    }
}
