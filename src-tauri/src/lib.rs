use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Wry};

/// Back / forward / reload / address bar, drawn on top of every page (see toolbar.js).
const TOOLBAR_JS: &str = include_str!("toolbar.js");

/// Where Tauri serves the app's own pages (start page, settings): http://tauri.localhost on
/// Windows and Android, tauri://localhost elsewhere.
const APP_ORIGIN: &str = if cfg!(any(windows, target_os = "android")) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

fn toolbar() -> TauriPlugin<Wry> {
    Builder::new("rmbrowser-toolbar")
        .js_init_script(TOOLBAR_JS.replace("__APP_ORIGIN__", APP_ORIGIN))
        .build()
}

/// [version, commit, repository] of the running build, for the update check on the settings page.
/// Builds made by GitHub Actions record the commit and repository they were built from (build.rs).
#[tauri::command]
fn build_info(app: tauri::AppHandle) -> (String, String, String) {
    let repo = env!("RMB_REPO");
    let repo = if repo.is_empty() { "rafikuddin/rmbrowser" } else { repo };
    (
        app.package_info().version.to_string(),
        env!("RMB_COMMIT").to_string(),
        repo.to_string(),
    )
}

// The window itself (start page, size, title) is declared in tauri.conf.json.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(toolbar())
        .invoke_handler(tauri::generate_handler![build_info])
        .run(tauri::generate_context!())
        .expect("error while running RmBrowser");
}
