use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

/// Back / forward / reload / address bar, drawn on top of every page (see toolbar.js).
const TOOLBAR_JS: &str = include_str!("toolbar.js");

fn toolbar() -> TauriPlugin<Wry> {
    Builder::new("rmbrowser-toolbar")
        .js_init_script(TOOLBAR_JS.to_string())
        .build()
}

// The window itself (start page, size, title) is declared in tauri.conf.json.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(toolbar())
        .run(tauri::generate_context!())
        .expect("error while running RmBrowser");
}
