# RmBrowser

A small browser: Rust ([Tauri 2](https://tauri.app)) around the system WebView, with a toolbar
(back, forward, reload, address bar, home) drawn on every page. GitHub Actions builds a Windows
`.exe` and an Android `.apk` on every push.

## Get the builds

1. Put these files in a GitHub repository, keeping the folder layout (including the hidden
   `.github` folder), and push to `main`.
2. Open the **Actions** tab. "Build RmBrowser" starts by itself, or press **Run workflow**.
   The first run takes about 15 minutes.
3. When it is green, open **Releases → Latest build**:
   - `RmBrowser.apk`: Android 7 or newer, 64-bit ARM (nearly every phone). Allow "install unknown
     apps" for your browser, then tap the file.
   - `RmBrowser.exe`: Windows 10/11, runs without installing. `RmBrowser-setup.exe` installs it.
     SmartScreen may warn about an unknown publisher: choose **More info → Run anyway**.

The same files are also kept for 90 days under each run's **Artifacts**.

## Updating

Replace the changed files in the repository and push. Each build gets the version `0.1.<run number>`.
The APK is signed with a key kept in the Actions cache, so new builds install over old ones. If
Android says the app conflicts with the installed one (the cache expires after 7 idle days),
uninstall RmBrowser once and install again.

## What is where

| Path | What it is |
| --- | --- |
| `src-tauri/src/lib.rs` | The Rust app: registers the toolbar script |
| `src-tauri/src/toolbar.js` | The toolbar and address bar injected into every page |
| `src-tauri/tauri.conf.json` | Name, start page (DuckDuckGo), window size |
| `.github/workflows/build.yml` | Builds the exe and apk, publishes the release |
| `cli/rmbrowser.rs` | The earlier terminal browser (also built as `rmbrowser-cli.exe`) |
| `app-icon.png` | Source for every icon size (`npx tauri icon app-icon.png`) |

## Build it yourself

```
npm install
npx tauri icon app-icon.png
npx tauri dev                          # desktop window
npx tauri build                        # Windows/macOS/Linux installer
npx tauri android init                 # once; needs Android Studio, JDK 17, NDK
npx tauri android build --apk
```

## Limits

- Browsing, tabs and history are those of the system WebView. There are no tabs, bookmarks or
  downloads yet.
- `window.open()` and `target="_blank"` links open in the same window.
- On Android, build is 64-bit ARM only. Ask for `armv7` or `x86_64` if you need them.
