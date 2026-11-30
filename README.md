# RmBrowser

A small browser: Rust ([Tauri 2](https://tauri.app)) around the system WebView. A toolbar (back,
forward, reload, address bar, home, menu) is drawn on every page, and the app has its own start
page and Settings, including an About page that tells you when a new build is on GitHub.
GitHub Actions builds a Windows `.exe` and an Android `.apk` on every push.

## Get the builds

One-time setup: GitHub does not let an upload create workflow files, so add these two by hand
(Add file → Create new file, type the path, paste the file's content, commit):

- `.github/workflows/build.yml` builds the exe and apk and publishes the release.
- `.github/workflows/apply-update.yml` unpacks an uploaded `update.zip`.

After that, every update is the same two steps:

1. Upload `update.zip` to the repository root (Add file → Upload files).
2. Wait. "Apply update.zip" unpacks it over the repository, deletes the zip and starts
   "Build RmBrowser". The first build takes about 15 minutes.

When the build is green, open **Releases → Latest build**:

- `RmBrowser.apk`: Android 7 or newer, 64-bit ARM (nearly every phone). Allow "install unknown
  apps" for your browser, then tap the file.
- `RmBrowser.exe`: Windows 10/11, runs without installing. `RmBrowser-setup.exe` installs it.
  SmartScreen may warn about an unknown publisher: choose **More info → Run anyway**.

The same files are also kept for 90 days under each run's **Artifacts**.

## Updating

Files in the zip overwrite the repository's files; files that are not in the zip stay. Each build
gets the version `0.1.<run number>`.

GitHub does not let Actions change files under `.github/workflows` with the built-in token, so
workflow files inside a zip are skipped (the run summary lists the ones that differ). Edit those by
hand, or add a repository secret named `WORKFLOW_TOKEN` (a personal access token that may write
workflows) and they are applied too.

The APK is signed with a key kept in the Actions cache, so new builds install over old ones. If
Android says the app conflicts with the installed one (the cache expires after 7 idle days),
uninstall RmBrowser once and install again.

## Settings and updates

Open **⋯ → Settings**, or type `rmbrowser://settings` in the address bar (`rmbrowser://start` is
the start page). **About RmBrowser** shows the version, whether you are up to date, and:

- **Check for updates** and **Download update**. The download opens in your system browser;
  open the file when it finishes (Android always asks before installing).
- **Check for updates automatically**: looks when RmBrowser starts and when you open the page.
  The start page shows a notice when a newer build exists.
- **Download updates over metered connections**: when off, RmBrowser asks before downloading on
  mobile data.

How it knows: every build records the commit it was made from. The build workflow publishes each
successful build as the release **Latest build** (tag `latest`), made from that commit. RmBrowser
asks GitHub's public API for that release and compares commits. Only builds made by GitHub Actions
know their commit; a build made on your own computer says it can't tell. The repository is public,
so no token is needed.

## What is where

| Path | What it is |
| --- | --- |
| `src-tauri/src/lib.rs` | The Rust app: toolbar script, `build_info` command, opener plugin |
| `src-tauri/src/toolbar.js` | The toolbar and address bar injected into every page |
| `src-tauri/tauri.conf.json` | Name, start page (`src/index.html`), window size |
| `src-tauri/capabilities/default.json` | What the app's own pages may ask Rust to do (websites get nothing) |
| `src/` | The start page, Settings, and the update check (`common.js`) |
| `.github/workflows/build.yml` | Builds the exe and apk, publishes the release |
| `.github/workflows/apply-update.yml` | Unpacks an uploaded `update.zip` and starts the build |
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
- Updates are downloaded and installed by you; there is no silent install or restart-to-update.
- `window.open()` and `target="_blank"` links open in the same window.
- On Android, build is 64-bit ARM only. Ask for `armv7` or `x86_64` if you need them.
