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
    /// The folder the file was saved in (empty for entries saved by older builds).
    #[serde(default)]
    pub folder: String,
    /// "downloading", "done" or "failed" ("" for entries saved by older builds: shown as done).
    #[serde(default)]
    pub status: String,
    /// The file was deleted from the Downloads page.
    #[serde(default)]
    pub removed: bool,
    /// Phone only: the number Android's download manager knows the file by (0: none), for "Open file".
    #[serde(default)]
    pub phone_id: i64,
    /// Windows only: the number to pause, resume or cancel a running download by (0: none, see dlctl).
    #[serde(default)]
    pub op: u64,
    #[serde(default)]
    pub paused: bool,
}

/// A download folder is kept only as a full path (it may be on a drive that is not plugged in right now, so it
/// does not have to exist). Anything else means "the system Downloads folder".
pub fn clean_download_dir(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty()
        || t.chars().count() > 500
        || t.chars().any(|c| c.is_control())
        || !std::path::Path::new(t).is_absolute()
    {
        return String::new();
    }
    t.to_string()
}

fn zero() -> u32 {
    0
}

/// Bumped when a saved setting needs to be changed once for everybody (see `migrate`).
const SETTINGS_VERSION: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub theme: String,  // "System" | "Light" | "Dark"
    pub engine: String, // "Google" | "DuckDuckGo" | "Bing" | "Ecosia"
    /// The list under the address bar also asks the search engine for suggestions (what is typed is sent to it; never from
    /// private tabs or for web addresses). Sites from the history and bookmarks are listed either way.
    pub suggest_search: bool,
    pub bookmarks_bar: String, // "always" | "newtab" | "never"
    pub https_only: bool,
    pub block_trackers: bool,
    /// Extensions: the built-in add-ons (see ui/addons.js).
    pub block_ads: bool,
    pub block_popups: bool,
    pub hide_cookie_popups: bool,
    pub dark_pages: bool,
    /// The chat length and session limit shown on claude.ai (ui/claudeusage.js).
    pub claude_usage: bool,
    /// The PDF editor (about:pdf) is offered in the menu.
    pub pdf_editor: bool,
    /// Sites where every add-on is paused.
    pub addon_off_sites: Vec<String>,
    pub show_home: bool,  // Home button in the toolbar
    pub home_url: String, // "" means the new tab page
    /// Phone: the extra button of the toolbar. "auto" is the action used most ("Based on your usage"), else "newtab",
    /// "share", "voice", "translate", "bookmark" or "listen". `toolbar_uses` counts those actions (not in private tabs).
    pub toolbar_shortcut_on: bool,
    pub toolbar_shortcut: String,
    pub toolbar_uses: std::collections::BTreeMap<String, u32>,
    pub show_sync_button: bool,
    pub show_tab_search: bool,
    pub vertical_tabs: bool,
    pub ctrl_tab_recent: bool, // Ctrl+Tab switches between the two most recent tabs
    pub hover_cards: bool,
    pub page_zoom: u32, // percent, for every page
    /// Phone, Accessibility: sites with a zoom of their own (percent), the zoom row in the menu, pinching where a page
    /// forbids it, and the offer of the simplified view of an article.
    pub site_zoom: std::collections::BTreeMap<String, u32>,
    pub zoom_menu: bool,
    pub force_zoom: bool,
    pub simplified_view: bool,
    /// Windows only: keep the system title bar. Off (the default) hides it and puts the tabs at the very top.
    pub system_titlebar: bool,
    /// Where downloads are saved. Empty: the system Downloads folder.
    pub download_dir: String,
    /// Ask where to save each file before it downloads.
    pub ask_download_location: bool,
    /// Open the Downloads page (in a background tab) when a download is done.
    pub show_downloads_done: bool,
    /// Autofill and passwords: offer to save a login after it was typed, suggest saved logins, suggest saved addresses.
    pub offer_save_passwords: bool,
    pub autofill_passwords: bool,
    pub autofill_addresses: bool,
    /// Languages: the preferred languages in order (codes from translate::LANGS), whether text fields are spell
    /// checked, and Google Translate: on or off, the language to translate into ("" follows the first preferred
    /// language) and the languages that are always or never translated.
    pub languages: Vec<String>,
    /// The language of the browser's own menus and pages (see ui/i18n.js). "" follows the device.
    pub ui_language: String,
    pub spell_check: bool,
    /// Phone: what websites may use. A site's own choice for location, camera, microphone (0 ask, 1 allow, 2 block),
    /// what a site without one gets ("ask" or "block"), third-party cookies ("block", "incognito" or "allow") and
    /// whether new tabs ask for the desktop site.
    pub site_perms: std::collections::BTreeMap<String, [u8; 3]>,
    pub perm_location: String,
    pub perm_camera: String,
    pub perm_microphone: String,
    pub cookies_3p: String,
    pub desktop_default: bool,
    /// Computers: notifications, kept apart from `site_perms` so that settings saved before still load. A site's choice
    /// (1 allow, 2 block) and what a site without one gets ("ask" or "block").
    pub site_notif: std::collections::BTreeMap<String, u8>,
    pub perm_notifications: String,
    pub use_translate: bool,
    pub translate_target: String,
    pub translate_always: Vec<String>,
    pub translate_never: Vec<String>,
    #[serde(default = "zero")]
    pub version: u32,
    /// Only read, from files saved by older builds (the old on/off switch for the bookmarks bar).
    #[serde(default, skip_serializing)]
    show_bookmarks_bar: Option<bool>,
}

/// The choices for the browser's own language: "" (the device's), English and the ones ui/i18n.js has.
pub const UI_LANGUAGES: [&str; 10] = ["", "en", "bn", "hi", "ar", "es", "fr", "pt", "ru", "zh"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "System".into(),
            engine: "Google".into(),
            suggest_search: true,
            bookmarks_bar: "always".into(),
            https_only: true,
            toolbar_shortcut_on: true,
            toolbar_shortcut: "auto".into(),
            toolbar_uses: Default::default(),
            block_trackers: true,
            block_ads: true,
            block_popups: true,
            hide_cookie_popups: false,
            dark_pages: false,
            claude_usage: true,
            pdf_editor: true,
            addon_off_sites: vec![],
            show_home: true,
            home_url: String::new(),
            show_sync_button: true,
            show_tab_search: true,
            vertical_tabs: false,
            ctrl_tab_recent: false,
            hover_cards: true,
            page_zoom: 100,
            site_zoom: Default::default(),
            zoom_menu: false,
            force_zoom: false,
            simplified_view: false,
            system_titlebar: false,
            download_dir: String::new(),
            ask_download_location: false,
            show_downloads_done: true,
            offer_save_passwords: true,
            autofill_passwords: true,
            autofill_addresses: true,
            languages: crate::translate::default_languages(),
            ui_language: String::new(),
            spell_check: true,
            site_perms: Default::default(),
            perm_location: "ask".into(),
            perm_camera: "ask".into(),
            perm_microphone: "ask".into(),
            cookies_3p: "block".into(),
            desktop_default: false,
            site_notif: Default::default(),
            perm_notifications: "ask".into(),
            use_translate: true,
            translate_target: String::new(),
            translate_always: vec![],
            translate_never: vec![],
            version: SETTINGS_VERSION,
            show_bookmarks_bar: None,
        }
    }
}

impl Settings {
    /// Brings settings saved by an older build (or an old backup) up to date.
    pub fn migrate(&mut self) {
        if self.show_bookmarks_bar.take() == Some(false) {
            self.bookmarks_bar = "never".into();
        }
        if self.version < 2 {
            // Google became the default search engine. Saved files only have DuckDuckGo because it was the default.
            self.engine = "Google".into();
        }
        self.version = SETTINGS_VERSION;
        if !matches!(self.bookmarks_bar.as_str(), "always" | "newtab" | "never") {
            self.bookmarks_bar = "always".into();
        }
        self.page_zoom = self.page_zoom.clamp(25, 300);
        for zoom in self.site_zoom.values_mut() {
            *zoom = (*zoom).clamp(25, 300);
        }
        if self.toolbar_shortcut != "auto" && !SHORTCUTS.contains(&self.toolbar_shortcut.as_str()) {
            self.toolbar_shortcut = "auto".into();
        }
        self.toolbar_uses.retain(|k, _| SHORTCUTS.contains(&k.as_str()));
        // The list of paused sites ends up inside a script, so only plain host names are kept.
        let mut seen: Vec<String> = vec![];
        for h in std::mem::take(&mut self.addon_off_sites) {
            if let Some(h) = clean_site(&h) {
                if !seen.contains(&h) {
                    seen.push(h);
                }
            }
        }
        seen.truncate(200);
        self.addon_off_sites = seen;
        self.download_dir = clean_download_dir(&self.download_dir);
        self.site_notif.retain(|site, v| clean_site(site).as_deref() == Some(site.as_str()) && (*v == 1 || *v == 2));
        // The languages end up in the web view's start-up options and in a script: only codes of the list are kept.
        self.languages = crate::translate::clean_languages(&self.languages);
        self.translate_target = crate::translate::clean_code(&self.translate_target).unwrap_or_default();
        if !UI_LANGUAGES.contains(&self.ui_language.as_str()) {
            self.ui_language.clear();
        }
        self.translate_always = crate::translate::clean_list(&self.translate_always);
        self.translate_never = crate::translate::clean_list(&self.translate_never);
    }
}

/// What the toolbar shortcut of the phone can be, besides "auto".
pub const SHORTCUTS: [&str; 6] = ["newtab", "share", "voice", "translate", "bookmark", "listen"];

/// A site name as the add-ons use it: lower case, no "www.", only letters, digits, dots and dashes.
pub fn clean_site(raw: &str) -> Option<String> {
    let mut h = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if let Some(rest) = h.strip_prefix("www.") {
        h = rest.to_string();
    }
    let ok = !h.is_empty()
        && h.len() <= 253
        && !h.starts_with(|c: char| c == '.' || c == '-')
        && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
    if ok {
        Some(h)
    } else {
        None
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct BackupItems {
    pub bookmarks: bool,
    pub history: bool,
    pub tabs: bool,
    pub settings: bool,
    /// Saved passwords and addresses, locked with a backup password. Off until the person sets one.
    pub passwords: bool,
}

impl Default for BackupItems {
    fn default() -> Self {
        Self { bookmarks: true, history: false, tabs: true, settings: true, passwords: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct BackupCfg {
    pub provider: Option<String>, // "OneDrive" (older files may still say "Google Drive")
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
    /// The phone app: when it last looked (seconds since 1970), so that it looks about every 6 hours.
    pub checked_at: u64,
}

impl Default for UpdateCfg {
    fn default() -> Self {
        Self { auto: true, idle_restart: false, last_check: None, checked_at: 0 }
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
    /// The pinned tabs, opened again at every start.
    pub pinned_tabs: Vec<String>,
}

fn path() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("rm-browser").join("state.json")
}

/// Read before the window is made: should it keep the system title bar? (Only Windows hides it.)
pub fn system_titlebar_pref() -> bool {
    fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str::<State>(&s).ok())
        .map(|st| st.settings.system_titlebar)
        .unwrap_or(false)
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
        st.settings.migrate();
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

    /// Saves everything. On computers the writing happens on a thread of its own (a page saves its history on every
    /// move, and the window must not wait for the disk); `flush` waits for it before the browser closes. A phone may
    /// end an app at any moment, so there it is written at once.
    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            #[cfg(any(test, target_os = "android", target_os = "ios"))]
            write_whole(&path(), &json);
            #[cfg(not(any(test, target_os = "android", target_os = "ios")))]
            let _ = writer().send(Write::Save(path(), json));
        }
    }

    /// Waits until everything saved so far is on the disk.
    pub fn flush() {
        #[cfg(not(any(test, target_os = "android", target_os = "ios")))]
        {
            let (done, wait) = std::sync::mpsc::channel();
            if writer().send(Write::Flush(done)).is_ok() {
                let _ = wait.recv_timeout(std::time::Duration::from_secs(5));
            }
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

/// Writes beside the file first and then puts it in its place: a crash in the middle leaves the old file whole.
fn write_whole(p: &std::path::Path, json: &str) {
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let beside = p.with_extension("tmp");
    if fs::write(&beside, json).is_err() || fs::rename(&beside, p).is_err() {
        let _ = fs::write(p, json);
        let _ = fs::remove_file(&beside);
    }
}

#[cfg(not(any(test, target_os = "android", target_os = "ios")))]
enum Write {
    Save(std::path::PathBuf, String),
    Flush(std::sync::mpsc::Sender<()>),
}

/// The thread that writes. Saves that pile up are written once, as the last of them.
#[cfg(not(any(test, target_os = "android", target_os = "ios")))]
fn writer() -> &'static std::sync::mpsc::Sender<Write> {
    static WRITER: std::sync::OnceLock<std::sync::mpsc::Sender<Write>> = std::sync::OnceLock::new();
    WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Write>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut latest = None;
                let mut waiting = Vec::new();
                let mut next = Some(first);
                let started = std::time::Instant::now();
                while let Some(w) = next {
                    match w {
                        Write::Save(p, json) => latest = Some((p, json)),
                        Write::Flush(done) => waiting.push(done),
                    }
                    // a moment for more to arrive, unless someone is waiting
                    next = if waiting.is_empty() && started.elapsed() < std::time::Duration::from_secs(2) {
                        rx.recv_timeout(std::time::Duration::from_millis(250)).ok()
                    } else {
                        rx.try_recv().ok()
                    };
                }
                if let Some((p, json)) = latest {
                    write_whole(&p, &json);
                }
                for done in waiting {
                    let _ = done.send(());
                }
            }
        });
        tx
    })
}
