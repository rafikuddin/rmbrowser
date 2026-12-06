<p align="center"><img src="assets/rm-browser.png" alt="RM Browser shield logo" width="160"></p>

# RM Browser

*Open source. Private. Secure.*

A small multi-OS browser written in Rust. It uses the operating system's own web engine
(WebView2 on Windows, WebKit on macOS, WebKitGTK on Linux) through [`wry`](https://crates.io/crates/wry),
with windows from [`tao`](https://crates.io/crates/tao).

**Status: not compiled yet.** The author had no way to download crates, so the code has only been
syntax-checked with `rustfmt` and the page scripts have been run against a mock. Expect a few
compile errors on the first `cargo build` (see "Unverified" below). Paste them back and they are quick to fix.

## What is in it

- Tabs, private tabs, address bar (URL, domain or search), back, forward, reload
- Star to bookmark, bookmarks bar, history, downloads list
- Menu with zoom and print
- Settings: theme, search engine (DuckDuckGo, Bing, Ecosia), bookmarks bar, HTTPS-only for typed addresses
- **Backup to Google Drive or OneDrive**
  - Sign in with the account. No passphrase.
  - One backup file per device, kept in an app-only folder.
  - On a fresh install, sign in and choose which device's backup to restore.
  - What goes in: bookmarks, history, open tabs, settings (each can be switched off). No passwords.

## Build

You need a recent stable Rust (`rustup`), then a web engine:

| System | Needs |
| --- | --- |
| Windows 10/11 | WebView2 runtime (already there on Windows 11) and the MSVC build tools |
| macOS | Xcode command line tools |
| Debian / Ubuntu | `sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libssl-dev libdbus-1-dev libxdo-dev` |
| Fedora | `sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel openssl-devel dbus-devel` |
| Arch | `sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3 openssl dbus base-devel` |

```sh
cargo run            # debug build
cargo build --release
```

## Turn on cloud backup

Backup needs an OAuth app from each provider. They are free and take a few minutes. The app only asks for
access to its **own private folder**, never your other files.

### Google Drive

1. In the [Google Cloud console](https://console.cloud.google.com/) create a project and enable the **Google Drive API**.
2. Set up the OAuth consent screen (External; add yourself as a test user while testing).
3. Create credentials, **OAuth client ID**, type **Desktop app**.
4. Copy the client ID and secret:

```sh
export RM_GOOGLE_CLIENT_ID="...apps.googleusercontent.com"
export RM_GOOGLE_CLIENT_SECRET="..."
```

Scope used: `drive.appdata` (a hidden app folder). Redirect: `http://127.0.0.1:<random port>`, which desktop clients allow without registering.

### OneDrive

1. In the [Entra admin center](https://entra.microsoft.com/) go to App registrations, **New registration**.
2. Supported account types: **Personal Microsoft accounts only** (or "any directory and personal accounts").
3. Add a platform: **Mobile and desktop applications**, redirect URI `http://localhost`.
4. Under Authentication, allow **public client flows**.
5. API permissions (delegated): `Files.ReadWrite.AppFolder`, `User.Read`, `offline_access`.

```sh
export RM_MS_CLIENT_ID="00000000-0000-0000-0000-000000000000"
```

Files go in `Apps/<your app name>` in OneDrive.

On Windows PowerShell use `$env:RM_GOOGLE_CLIENT_ID = "..."` instead of `export`.
Without these variables the browser still works. Pressing Connect just shows an error.

### Where things are stored

| What | Where |
| --- | --- |
| Bookmarks, history, settings | `state.json` in your user data folder, under `rm-browser/` |
| Cloud sign-in (refresh token) | The system keychain: Windows Credential Manager, macOS Keychain, Secret Service on Linux |
| Backups | Google Drive app-data folder, or OneDrive app folder: `rm-<device id>` per device |

## How the code is laid out

```
src/main.rs      window and event loop
src/browser.rs   tabs, layout, menu, IPC between the pages and Rust
src/state.rs     saved data (JSON)
src/oauth.rs     sign-in in the system browser (PKCE, loopback), token refresh
src/cloud.rs     upload, list, download, delete backups (Drive and OneDrive)
ui/chrome.html   tab strip, address bar, bookmarks bar
ui/menu.html     the menu popup
ui/pages.html    new tab, settings, history, bookmarks, downloads, help, welcome
assets/          logo files (see below)
build.rs         Windows icon for the .exe
packaging/       macOS Info.plist and Linux .desktop file used by the GitHub build
```

Each tab is its own web view. The tab strip and menu are two more web views drawn on top. Internal pages are
served from `app://localhost/...` (`http://app.localhost/...` on Windows) and talk to Rust with
`window.ipc.postMessage`. Only those pages are allowed to send commands.

## Logo and icons

| File | Used for |
| --- | --- |
| `assets/rm-browser.png` | 512 px shield, transparent background. Use it for a Linux `.desktop` file or a macOS `.icns` |
| `assets/icon.ico` | Windows `.exe` icon (16 to 256 px). Not wired into the build yet, see below |
| `assets/icon-128.rgba` | Raw pixels for the window and taskbar icon, loaded in `src/main.rs` |
| `assets/mark-256.png` | Shown on the new tab, welcome and help pages, served at `/logo.png` |
| `assets/logo-original.png` | The full logo as you supplied it, with the wordmark and tagline |

The shield was cut out of the original and flattened over white inside its outline, so it looks the same on light and dark
backgrounds. The original's "RM" letters were semi-transparent and turned muddy on dark themes. The wordmark is not in the
app icon because the dark navy text vanishes on a dark taskbar. The app draws "RM Browser" as live text instead.

On Windows, `build.rs` puts `assets/icon.ico` on the `.exe` file itself. On macOS the GitHub build makes the `.icns`
from `assets/rm-browser.png`. On Linux the `.deb` installs the PNG for the menu entry.

## Build all platforms on GitHub

Two workflow files do the work. They are not in `update.zip` on purpose (GitHub does not let an automatic job change
workflow files), so add them once by hand:

1. On GitHub: **Add file, Create new file**. Name it `.github/workflows/build.yml`, paste the contents of `build.yml`, commit.
2. Do the same for `.github/workflows/apply-update.yml`.
3. **Add file, Upload files**, drop `update.zip` in the main folder, commit.

**Apply Update** unpacks the zip over the repo, deletes the zip, commits, then starts **Build RM Browser**.
Next time you have a new `update.zip`, just upload it the same way.

Rules for `update.zip`: files at the top level (or inside one wrapping folder that holds `Cargo.toml` or `src`);
it never changes `.git` or `.github`; to remove files, list their paths in a text file named `DELETE.txt` inside the zip.

When the build finishes (about 10 to 20 minutes the first time) open **Releases, RM Browser latest build**:

| File | For |
| --- | --- |
| `RM-Browser-windows-x64.zip` | Windows 10/11. Unzip and run `rm-browser.exe`. Needs the WebView2 runtime (built into Windows 11) |
| `RM-Browser-macos-universal.zip` | macOS 11+, Apple silicon and Intel. Not notarized, so the first time right-click the app and choose Open |
| `RM-Browser-linux-amd64.deb` | Debian, Ubuntu, Mint: `sudo apt install ./RM-Browser-linux-amd64.deb` |
| `RM-Browser-linux-x64.tar.gz` | Other Linux: unpack into `/usr/local` or run the program inside |

For a numbered version, push a tag such as `v0.1.0`. The build then makes a release with that name.
Run it by hand any time from **Actions, Build RM Browser, Run workflow**.

If Apply Update says it has no permission to push, open **Settings, Actions, General, Workflow permissions** and choose
**Read and write permissions**.

The first run is also the first real compile of this code, so expect it to fail once or twice. Open the red job, copy the
error text and send it over.

### Mobile (Android and iOS)

The workflow already has Android and iOS jobs, but they skip with a notice until the mobile projects exist. A phone
version needs real work first: wry draws one web view per window on phones, so the tab strip and the page
cannot be separate web views like on a computer. The usual path is `cargo install cargo-mobile2`, then `cargo mobile init`
with the wry template, which makes `gen/android` and `gen/apple`. Once those folders are in the repo the jobs build them.
These two jobs have never been run.

- **Android:** with no key set it builds a test APK that cannot be updated over another build. For a proper APK add four
  repository secrets (Settings, Secrets and variables, Actions): `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`,
  `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`. Never put the key file in the repo.
- **iOS:** the build is unsigned. An unsigned `.ipa` cannot be installed as it is. To run on an iPhone it has to be signed
  with an Apple developer account, or re-signed with a tool such as Sideloadly.

## Known limits

- Not compiled or run yet (see below)
- No find-in-page, no share, no desktop-site switch
- Back and Forward buttons are always enabled
- Backup frequency and "Wi-Fi only" are saved but nothing schedules backups yet. Use **Back up now**
- "Block trackers" is saved but does nothing yet
- HTTPS-only upgrades only addresses typed in the address bar
- No password manager, so passwords are not backed up
- Android, iOS and the BSDs are not wired up
- Restoring merges bookmarks and history by address and replaces settings

## Unverified

These are the calls most likely to need a small change when you first build, because their exact
shape depends on the `wry` / `tao` version:

- `WebViewBuilder::with_incognito`, `WebView::zoom`, `WebView::print`
- `WebView::load_url`, `evaluate_script`, `set_bounds`, `set_visible`, `focus`, and `with_bounds` on the builder
- `build_gtk` on Linux and `build_as_child` elsewhere
- `with_new_window_req_handler`, `with_download_started_handler`, `with_on_page_load_handler`, `with_document_title_changed_handler`
- `tao` user events (`EventLoopBuilder::with_user_event`, `EventLoopProxy::send_event`)
- `keyring` 3.x feature names

`Cargo.toml` pins `tao 0.37` and `wry 0.56`. If a method is missing, check its docs on docs.rs for that version.
