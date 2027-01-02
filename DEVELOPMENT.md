# RM Browser: developer notes

[Back to the README](README.md)

A small multi-OS browser. The computer versions are written in Rust; so is the Android version, which is newer and has fewer features (see "Android" below).
The computer versions use the operating system's own web engine
(WebView2 on Windows, WebKit on macOS, WebKitGTK on Linux) through [`wry`](https://crates.io/crates/wry),
with windows from [`tao`](https://crates.io/crates/tao).

**Website and downloads:** <https://rafikuddin.github.io/rmbrowser/>

**Status: early builds.** GitHub builds the Windows, Linux, macOS and Android versions (macOS only when GitHub has a
free Mac to build on). Much of it has not been tried on real devices.

## What is in it

- Tabs, private tabs, address bar (URL, domain or search), back, forward, reload
- **Address bar suggestions** (computers) like Chrome's: type and a list opens under the bar with the sites you have been to, the line that searches
  for what you typed and your search engine's own suggestions; the rest of a site's name is filled in and selected; arrow keys, Enter and Esc work as
  in Chrome. See "On the computer (address bar suggestions)".
- Star to bookmark, bookmarks bar, history, downloads list
- Menu with zoom and print
- **Updates itself** like Edge: checks GitHub in the background, downloads the new build, then shows
  "Restart to finish updating" (see "Updates" below)
- A new tab page like Chrome's: logo, a round search box, and shortcut tiles (your bookmarks, then the sites you visit most)
- Google is the default search engine (DuckDuckGo, Bing and Ecosia are one click away)
- Appearance options like Chrome's: mode (system, light, dark), Home button with a home page (new tab page or an address),
  bookmarks bar (always, only on the new tab page, never), tab position (horizontal or vertical), tab search button,
  Ctrl+Tab between the two most recent tabs, tab hover cards with a picture of the page, a backup button on or off, and page zoom for every page
- **No title bar on Windows.** The tabs go to the very top like Chrome, with minimize, maximize and close buttons at the
  right. Drag the empty part of the tab strip to move the window (double press to maximize or restore) and drag the thin
  frame round the window to resize it. If it misbehaves, Settings, Appearance, Window, **Use system title bar** puts the
  normal Windows title bar back at once. macOS and Linux keep their own title bar.
- **Extensions (built-in add-ons).** Settings, **Extensions** (or type `about:extensions`, or use the menu's Extensions
  item). Five add-ons, each with an on/off switch and a Details button, like Chrome's extensions page:
  Ad blocker, Tracker blocker, Pop-up blocker, Hide cookie pop-ups, and Dark pages. Ads, trackers and pop-ups are on by
  default; cookie pop-ups and dark pages are off. The menu shows how many ads and trackers were blocked on the page and has
  **Pause add-ons on this site** (and the same page in Settings lists paused sites, where you can also add one by name).
  See "Add-ons" below for how they work and what they cannot do.
- Settings: also HTTPS-only for typed addresses
- **Default browser, passwords and autofill**: a Default browser section (computers), a password manager that saves and fills
  logins from an encrypted file, and saved addresses (computers). See "Default browser, passwords and autofill" below.
- **Languages** (computers; the phone app has only the preferred languages): Settings, Languages has Preferred languages, Spell check and Google Translate, like
  Chrome's. A "Translate page" item is in the main menu. See "Languages" below.
- **Backup to OneDrive** (Google Drive backup was removed)
  - Sign in with the account. Only saved passwords need a backup password as well.
  - One backup file per device, kept in an app-only folder.
  - On a fresh install, sign in and choose which device's backup to restore.
  - What goes in: bookmarks, history, open tabs, settings (each can be switched off), and, if you turn it on, saved
    passwords and addresses (see "Passwords and autofill in the backup").

## Android

The phone app is the Rust one in `android-rust/` (see "Android in Rust" below). The Java app that was in `android/` has been
**removed**. The GitHub build makes `RM-Browser-android-rust-test.apk` (or `RM-Browser-android-rust.apk` if you set the signing key).

**If the Java app is still on your phone:** it stays there and works, but gets no more updates. The Rust app installs next to
it and starts empty. Saved passwords and addresses do **not** move over. Bookmarks and history can: back up to OneDrive in the
old app, then restore in the Rust one. The Java app never put passwords in a backup.

**Signing:** without your own key, GitHub signs each build with a throw-away key, so a newer build cannot be installed over
the old one (remove it first, which deletes its data). To install over it, make a key once and add four repository secrets
(Settings, Secrets and variables, Actions): `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`ANDROID_KEY_PASSWORD`. Never put the key file in the repo (`.gitignore` already skips `*.jks`). Keep the key and its
passwords safe: if you lose them you cannot ship an update over the installed app. Without your own key the app's own
updating cannot work either (it says so under Settings, About RM Browser).

## The browser's own language

`ui/i18n.js` holds the menus and main screens in Bangla, Hindi, Arabic, Spanish, French, Portuguese, Russian and Chinese,
one line per English text. It is put into the browser's pages and toolbar, where it replaces text as it is drawn; web pages are
never touched, and an element marked `translate="no"` (page titles, names the person typed) is left alone. A text that is not
listed stays English: long explanations, the legal pages, notices from Android itself and most pop-up messages. To add a
language, add a column to the list, its code to `CODES` and to `UI_LANGUAGES` in `src/state.rs`, and its name to `UI_LANGS`
in `ui/pages.html`. The translations were written by an AI: ask a native speaker to check them.

## Android in Rust

`android-rust/` is the phone app written in Rust, as asked ("make the Android version in Rust"). You chose **one web view** and
to **replace the Java app**, and the Java app is now removed. It installs as `app.rmbrowser.rust`, called "RM Browser".

**Why one web view.** The computer versions use a toolbar web view plus one web view per tab. On Android wry supports one web
view only (its `build_as_child` is the same as a normal web view and `set_bounds` does nothing), so tabs are a list of addresses
and the toolbar is drawn on top of pages.

**Keeping saved things away from web pages.** The bar inside a web page shares that page's JavaScript world, so a hostile page
could read whatever the app sent to it. The tab list, history, bookmarks and recent searches are therefore never sent there.
They are shown in the **panel**: a second web view made by `Panel.java`, outside wry, which never loads a web page and is shown
over the page only while the address box, tab list, menu or Translate is open. The same `phone-bar.js` runs in both places
(`window.__RM_PANEL` tells it which). The page's copy asks for the panel and does what only the page can (find, listen,
Reading mode, back). `logic.rs` takes only a few harmless commands from a web page (`PAGE_CMDS`), and the browser's own pages
must send a token that is put into them when they are served. A web page can still hide or cover its copy of the bar and press
its few buttons, and can read which sites have the add-ons paused.

**How it is built**

```
android-rust/rust/src/rules.rs   addresses, search, and the list of tabs (standard library only, tested on its own)
android-rust/rust/src/logic.rs   what happens for each message of a page or of the bar (no Android in it; tested)
android-rust/rust/src/app.rs     the window, the web view, the event loop and the connection to wry (Android only)
android-rust/ui/phone-bar.js     the address bar (in every page); tab list and menu (in the panel)
android-rust/app/.../Panel.java  the web view of the panel, which no web page is loaded into
android-rust/app/                the Gradle project: manifest, theme, MainActivity.kt, icons
android-rust/smoke.sh            starts the app on an emulator in the GitHub build and reads its log
src/state.rs, translate.rs             the desktop files, used as they are (saved data, languages)
ui/pages.html                    the same new tab, settings, history and bookmarks pages as the other versions
```

wry shows **one** web view on Android, so the tabs have no views of their own, and the bar over a page is a small
script (`phone-bar.js`) that wry puts into every page; it draws the bar at the top in a shadow tree and moves the page down
52 px. A tab is an entry in a list in Rust (address, title); changing tab loads that address in the one web view. The Rust
program is a library (`librm_phone.so`) built by `cargo-ndk`; wry writes a few Kotlin files while it is built
(`WryActivity` and others, into `android-rust/app/src/main/kotlin/generated`, not kept in the repo) and `MainActivity.kt`
only sets the folder where Rust saves its files.

- **Sliding**: a finger going up puts the bar away, one coming down brings it back (touch events, not the scroll
  position, which some sites do not change). On a site whose own header is pinned to the top (YouTube) the bar starts
  away and no room is made for it, so that it does not lie over that header.
- **No HTML from text** in `phone-bar.js`: sites with "Trusted Types" (YouTube) throw on `innerHTML`, and the bar never
  appears. The icons are built with `createElementNS`.

**What it has:** the address bar (typed address or search with your engine, HTTPS-only for typed addresses), the list of recent
searches and site matches under the box, the tab list (new tab, switch, close, close all), bookmarks (add, remove, the
Bookmarks page), history (written when a page has loaded, the History page, clear), the new tab page, the Settings page with
Search engine, Appearance and Languages, and a menu with the rows the Java app's menu had (see "The menu in the Rust app" below).
The same saved-data file shape as the computer version. **Add-ons (new):** the ad blocker, tracker blocker, pop-up blocker,
*Hide cookie pop-ups*, *Dark pages*, the list of sites where add-ons are paused, and *Text size* (Page zoom), see below.

**What it does not have yet** (the pages say "That is not in the Rust version of RM Browser yet." when you press such a button,
and the switches for these show as off):
- the page is loaded again when you switch tabs, so form text is lost (the scroll position is remembered and put back once the
  page has loaded, retrying for about three seconds or until you touch the page); tab pictures in the tab list. A switch
  without a reload cannot be done with one web view at all (private tabs are half-done, see below);
- links that open a new window; Add to Home screen.

**Search suggestions on the phone (new).** When the typing in the address bar pauses, the words are sent to the search
engine chosen in Settings, and up to six of its suggestions are listed under your own sites. Nothing is sent from private
tabs, for web addresses, or with **Show search suggestions** (Settings, Search engine) off. It is on by default, as on the
computers. It has not been tried on a phone.

**Phone features added next (new).** wry does not offer these Android calls, so a thin layer of Java does them (`app/src/main/java/.../Bridge.java` and
`Sites.java`) and Rust decides what happens (`logic/device.rs`). Web pages cannot talk to that layer.
- **Links from other apps, default browser.** The app can open `http` and `https` links, and the menu has *Make RM Browser
  default* while it is not. A link opens in a new tab (or in the empty new tab you are on).
- **Downloads.** Files go to the phone's Download folder through Android's download manager, with the site's cookies, and are
  listed on the Downloads page (not from private tabs). Downloads a page builds itself (`blob:` and `data:`) do not work.
- **Website permissions.** Location, camera and microphone, for `https` sites only: a box asks, with *Remember my choice for
  this site*. Settings has the default (ask or block) and the saved sites.
- **Notifications and more settings.** The Notifications row opens Android's settings for this app; third-party cookies
  (block, private tabs, allow) and *Desktop site by default* work. Sites cannot send notifications: the web view has no web
  notifications.

**Passwords and autofill on the phone (new).** Settings, Autofill and passwords, as on the computers. After a sign-in the
app asks *Save password?* (or *Update password?*); when you press a sign-in or address field, a strip at the bottom of the
screen lists what is saved for that site, and nothing is filled until you press one. Top page only, not inside frames. They
are kept encrypted on the phone; the key is random and locked by the Android Keystore (`DataKey.java`). A page gets one
narrow channel that carries only these messages, and the app checks which site sent them. Removing the app, or clearing its
data, removes the saved passwords for good: they are never backed up. If the phone's web view lacks the needed feature,
nothing is offered.

**OneDrive backup on the phone (new).** Settings, Backup and Sync, **Connect**: the Microsoft sign-in page opens in RM
Browser itself, in the tab you are on, and the tab goes back to Backup and Sync when you are done. The back button or
another address ends the sign-in; it waits 10 minutes. Back up now, the list of backups, restore and delete work as on the
computers. Restoring a computer's backup keeps the phone's own site permissions, cookie and desktop-site settings; at most
10 tabs are opened. Nothing schedules backups. If Android stops RM Browser while you are signing in, press Connect again.

- **Use your phone's web browser** (a link on the same screen) is the other way: the page opens in another browser and ends
  with a link back. Use it if Microsoft refuses the sign-in inside RM Browser. **The inside way has not been tried with a
  real Microsoft account yet**, and on one Windows computer Microsoft answered `server_error` to a sign-in shown inside RM
  Browser. Passkeys may also not work in a page shown inside an app.
- Signing in inside RM Browser can leave you signed in to Microsoft's websites here, until you sign out on one of them
  (**Clear browsing history** does not do it). Disconnect removes the backup's access, not that website sign-in.

**Self-update on the phone (new).** A build made on GitHub looks in the release **latest** about every 6 hours when you open
it (and when you press **Check for updates**). With **Update automatically** on, a newer build is downloaded when the
connection is not metered and its SHA-256 is checked; on mobile data there is a **Download** button. The first time, press
**Install**: Android asks you to allow RM Browser to install apps and to confirm. After that, on Android 12 or later, a
downloaded build is installed by itself about a minute after you leave the app, where the phone allows that without asking;
your tabs come back the next time you open it. It waits if a private tab is open, something is playing, or a OneDrive sign-in
was opened in the last 15 minutes, and anything typed into a page is lost, as whenever Android closes an app. Turn **Update
automatically** off to stop all of this. Some phones always ask, and Android 17 asks until this app targets a newer Android. It
needs your own signing key: a build signed with the throw-away key is refused by Android, and the app says so instead of
downloading it. So the first build with your key has to be installed by hand.

**Home in the Rust app (new).** A house button left of the address box, and **Home** in the menu. Both open the start page,
or the address set under Settings, Appearance. **Show home button** there hides the button; the menu row stays.

**The menu in the Rust app (new).** The three-dot menu has the rows the Java app's menu had, in the same order: the round
buttons (Back, Forward, bookmark star, Reload or Stop), **Home**, New tab, New Incognito tab, Add tab to new group / Add tab to group /
Remove tab from group, History, Bookmarks, Downloads, and for web pages Share, Find in page, Translate / Show original, Listen to
this page, Show Reading mode, Add to Home screen and Desktop site, then Extensions, Pause add-ons on this site, Delete browsing
data, Settings, Help and About. The menu scrolls when the screen is short. What each row really does:
- **Back / Forward / Reload / Stop** use the web view's history (`history.back()`, and the Navigation API to grey the buttons out
  when it exists). There is one web view for all tabs, so its history is shared: after you switch tabs, Back can go to a page
  that was in another tab.
- **Find in page** looks through the visible text of the page, case-insensitive, up to 3,000 matches, and paints them with the
  browser's highlight list (`CSS.highlights`; yellow, the current match orange), so the page is not changed. Text that is split
  by tags inside a word, text inside shadow trees and text in frames are not found. Without the highlight list it selects the
  match instead.
- **Show Reading mode** and **Listen to this page** run `ui/reader.js` (it is put into the bar's script
  by `app.rs`; the reading view starts below the bar). Listen uses the web view's `speechSynthesis` in pieces of up to 3,000
  characters; **Pause** stops the voice and **Resume** says the piece again from its start (Android's web view cannot really
  pause). If this web view has no speech, a message says so.
- **Desktop site** is per tab and not kept for the next start. The app tells the web view to send a computer's user agent and
  to follow a wide layout (`Bridge.java`, `desktopSite`), loads the page again, lays it out 1024 px wide and tells the page's
  scripts that they run on a computer. The page starts zoomed out (pinch to read); the bar stays its usual size. A site may
  still choose its phone page by other signs.
- **Extensions** and **Delete browsing data** open the Settings sections *Add-ons* and *Privacy and security*; deleting the history is there. Cookies and cache are not deleted.
- **Pause add-ons on <site>** adds or removes the site (no "www.", no port) in the list of paused sites and loads the page again;
  it is not shown on pages the add-ons never run on (the Microsoft sign-in pages) or on the browser's own pages.
- **New Incognito tab** is half of a private tab: the pages are **not written to the history**, the tab is **not kept for the
  next start**, the bar turns dark with a hat, the tab list has an "Incognito tabs" section and the private start page says what
  is and is not true. **Cookies, site data and the cache are shared with the normal tabs** (one web view cannot keep them apart),
  so a site you are signed in to in a normal tab is signed in here, and nothing is cleared when the last private tab closes.
- **Tab groups** (name and one of nine colours): *Add tab to new group* opens a small editor; *Add tab to group* lists the
  groups; *Remove tab from group*. In the tab list the groups have a heading with a colour dot, tap it to rename, recolour or
  ungroup. Tabs of a group sit side by side. Groups are kept for the next start (as `group:` lines next to the tab addresses in
  `restore_tabs`, ignored when damaged). Private tabs cannot be grouped.
- **Translate / Show original** translates the page **where it is**, like on computers: `ui/pagetr.js` is put into the page,
  hands over its text in batches, and the app asks Google Translate (`logic/pagetr.rs`), so **Google gets the page's text**
  (the panel says so). Text that appears later is translated too. Only public web pages; leaving or reloading the page shows the
  original again. There is no automatic offer on the phone.
- **Add to Home screen** is shown dimmed and says it is not in the Rust version yet: it needs Android's shortcut manager.
Tests: the `logic.rs` tests (including what a web page is refused), and `phonecore-test.rs` for the tab and group rules.

**The add-ons in the Rust app.** It uses the same `ui/addons.js` and `ui/blocklist.txt` as the computer version, in a "live" mode
(`live:true` in the settings it starts with). A web view of wry takes its start-up scripts once, so they cannot be changed after
the view is made. So the script is started with the switches as they were when the app started, installs all of its parts, reads
each switch every time it is used, and the app sends the current switches (`window.__rmCfg({...})`, from `addon_cfg()` in
`logic.rs`) each time a web page starts and finishes. A switch you change in Settings therefore applies to the next page you
open; a page already open keeps what it had. What this cannot do, as on the computer: a tag written in the page's HTML may
already have started its request before the script removes it (the test `addons-test.js` prints this limit), so it blocks less
than a blocker that can look at every request. *Text size* is the CSS `zoom` of the `<body>`, not Android's text size: it
scales the whole page like browser zoom, and a site that sets its own sizes in `vw` units may look off. *Dark pages* turns the
`<html>` element over with a filter; the bar is also drawn on that element, so it gets the opposite filter (its colours come out
about 9% off pure white and black). The sign-in pages of Microsoft never get add-ons. Tests: `addons-live-test.js` (a real
Chromium, 47 checks: switches at the start and changed afterwards, pop-ups through the devtools protocol without a click, paused
sites, zoom on the body only, dark pages with a fixed bar that keeps its place while scrolling) and the `logic.rs` tests.

**Security.** `window.ipc` exists in every page, so a web page can send messages to the app. The app accepts commands from the
browser's own pages only (the exact address `http://app.localhost` and what is below it), and from the bar's script only when
the message carries a secret that is made new on each start and put into that script only. A web page cannot read it: the script
holds it in a closure and answers through a function named from the first 16 of its 32 letters. A page could still find
that function and call it (it can then only make the bar show a message), and a page can cover the bar with its own drawing,
as with any in-page bar. The logic is tested for this: web pages and look-alike addresses such as
`http://app.localhost.example.com/` get nothing (`web_pages_cannot_talk_to_the_browser`).

**The build** (`Android (Rust)` in `build.yml`): it installs the Rust Android targets and `cargo-ndk`, runs the logic tests on the
build computer, builds `librm_phone.so` for arm64 (phones) and x86_64 (the emulator), then builds the APK with Gradle and names it
`RM-Browser-android-rust.apk` (your key) or `RM-Browser-android-rust-test.apk`. A second job starts the app on an emulator
(Android 14) for 30 seconds and publishes its log and a screenshot as the artifact `android-rust-smoke`. Both jobs are allowed
to fail without stopping the other builds from publishing.

To build it yourself you need Rust with the two Android targets, `cargo install cargo-ndk`, and the Android NDK; then, from
`android-rust/rust`, run with `WRY_ANDROID_PACKAGE=app.rmbrowser.phone WRY_ANDROID_LIBRARY=rm_phone` and
`WRY_ANDROID_KOTLIN_FILES_OUT_DIR=<repo>/android-rust/app/src/main/kotlin/generated` set:
`cargo ndk -t arm64-v8a -o ../app/src/main/jniLibs build --release`, then `./gradlew assembleRelease` in `android-rust/`.
The package names must agree in four places: `WRY_ANDROID_PACKAGE`, `namespace` in `app/build.gradle`, the folder of
`MainActivity.kt`, and the names in `android_binding!` in `app.rs` (`app_rmbrowser`, `phone`).

**Why the app's target is Android 14 (`targetSdk 34`):** from 35 on, Android draws apps under the status bar, and this bar
would be hidden there. Moving to 35 means leaving room for the system bars (`WindowInsets`) in the page.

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

## Passwords and autofill in the backup

Off until you turn it on: **Settings, Backup and Sync, Passwords and autofill**, then choose a backup password of at least
8 characters. It works on computers and Android.

- The saved passwords, the "never save" sites and the addresses are encrypted on the device before upload: Argon2id
  (64 MiB, 3 passes) makes a key from the backup password, ChaCha20-Poly1305 encrypts with it (`src/secrets.rs`).
- The backup password is not uploaded or kept. The device keeps the key made from it, inside the encrypted vault file,
  so that later backups do not ask again.
- Restoring asks for the backup password, or you can restore everything else without the passwords. Restoring only adds:
  a password already saved for the same site and user name is kept as it is.
- **If you forget the backup password, the passwords cannot be recovered from that backup.** Change it on a device that
  still has them, then back up again.
- Anyone who gets the backup file can try guessing the password on their own computer, so use a long one.
- A backup without passwords never replaces one that has them (switch off, nothing saved yet, or the password store
  deleted): the older one stays in the restore list until you use **Delete this device's backup**.
- Versions from before this feature restore such a backup without the passwords.

## Cloud backup (OneDrive)

Backup goes to **OneDrive** only. Google Drive backup was removed. Nothing has to be typed in: RM Browser comes with its
Microsoft application (client) ID built in (`5ec681a8-7ac2-41b6-ad32-dca011f0bb83`, in `src/oauth.rs`). That ID is a public
identifier, not a secret: it is part of every sign-in address. There is no "Sign-in keys" section in the settings any more.
Press **Connect** under Backup and Sync. The Microsoft sign-in page opens in your **web browser** (the one Windows uses for
links; the first time Windows may ask which app to use: choose your browser and press *Always*). Choose your account there.
The page it comes back to is `http://localhost:<port>`, answered by a small server that RM Browser runs for a few minutes.

- **Sign in inside RM Browser** (a link under the Account row) opens the Microsoft page in a tab of RM Browser itself, and
  the tab closes by itself when the sign-in is over. **This did not work on the one computer it was tried on**: Microsoft
  answered `server_error` after the sign-in, while the same sign-in in the default browser worked. So it is the second
  choice, not the default. The add-ons are always off on Microsoft's sign-in addresses (`login.microsoftonline.com`,
  `login.live.com`, `account.live.com`, `login.microsoft.com`), in case a blocker was the cause; that was not confirmed.
- If RM Browser is itself chosen as the Windows default browser, **Connect** opens the page in RM Browser, the same as the
  link above. Keep another browser as the default for the sign-in, or choose RM Browser only after connecting.
- When Microsoft sends the browser back with an error, the dialog shows the error and Microsoft's description
  (for example `server_error: AADSTS...`), cut to 500 characters, so a problem can be told apart from a problem with the
  app registration. Saying no or closing the window is shown as "Sign-in was cancelled".
- The sign-in always asks which account to use (`prompt=select_account`).

The app only asks for access to its **own private folder** in OneDrive (`Files.ReadWrite.AppFolder`), never your other files.
Files go in `Apps/<your app name>` in OneDrive.

**The app registration has to stay as it is for sign-in to work.** In the [Entra admin center](https://entra.microsoft.com/)
(App registrations) the application with that ID needs:

1. Supported account types that include **personal Microsoft accounts**.
2. A platform **Mobile and desktop applications** with the redirect address `http://localhost`.
3. Under Authentication, **public client flows** allowed.
4. API permissions (delegated): `Files.ReadWrite.AppFolder`, `User.Read`, `offline_access`.

To try a different registration while developing, set the environment variable `RM_MS_CLIENT_ID` when starting the
browser (on Windows PowerShell: `$env:RM_MS_CLIENT_ID = "..."`).

**If this computer was connected to Google Drive before:** the next start drops that connection and removes its saved
sign-in from the system keychain. Old backups in Google Drive are not touched or deleted, but this browser can no
longer read them. Typed keys that older builds saved in `state.json` are ignored.

The old GitHub secrets `RM_GOOGLE_CLIENT_ID`, `RM_GOOGLE_CLIENT_SECRET` and `RM_MS_CLIENT_ID` are no longer read by the
build, so they can be deleted from the repository settings. The newest `build.yml` no longer mentions them.

### Where things are stored

| What | Where |
| --- | --- |
| Bookmarks, history, settings | `state.json` in your user data folder, under `rm-browser/` |
| Cloud sign-in (refresh token) | The system keychain: Windows Credential Manager, macOS Keychain, Secret Service on Linux |
| Backups | OneDrive app folder: `rm-<device id>~<name>~<os>~<codes>.json`, one file per device |

## How the code is laid out

```
src/main.rs      window and event loop
src/browser.rs   tabs, layout, menu, IPC between the pages and Rust
src/state.rs     saved data (JSON)
src/oauth.rs     sign-in (PKCE, loopback), token refresh
src/launch.rs    a web link given on the command line, and starting again after a quit (standard library only)
src/adblock.rs   what the ad blocker stops (computers and Android)
src/netblock.rs  stops those requests in WebView2 (Windows)
src/dlctl.rs     Pause, Resume and Cancel of running downloads (Windows)
src/video.rs     fetches the video the Download button asked for (computers)
src/videolink.rs what that button may ask for and what the file is called (also used by Android)
ui/selmenu.js    asks for the menu for selected text (computers); ui/context.html draws it, in a view of its own
ui/favicon.js    names the page's logo; src/favicon.rs fetches it (no cookies, 96 KB at most, memory only) for the tab
src/ask.rs       Ask Claude: the message made from a page's text (also used by Android); ui/ask.html is the panel
src/hls.rs       reads an HLS playlist and joins its pieces into one file (also used by Android)
src/files.rs     the Downloads page's file checks, Open file, Open containing folder and Rename (standard library only)
src/sites.rs     computers: what a website may use (location, camera, microphone, notifications)
src/permissions.rs  computers: puts those rules in front of each web view
src/update.rs    looks for a newer build on GitHub, downloads and checks it, starts the install
src/cloud.rs     upload, list, download, delete backups (OneDrive)
ui/chrome.html   tab strip (or tab list on the side), address bar, bookmarks bar
ui/tabsearch.html  the "search tabs" list
ui/menu.html     the menu popup
ui/pages.html    new tab, settings (including Extensions), history, bookmarks, downloads, help, welcome
ui/addons.js     the add-ons: runs at the start of every web page
android-rust/    the phone app in Rust (see "Android in Rust")
src/dialogs.rs   Downloads: the folder window (Change) and the Save As window, file name clean-up (standard library only)
src/passwords.rs password manager rules: which sites hold logins, matching, cleaning, the vault file layout (standard library only)
src/vault.rs     the encrypted file of passwords and addresses, and its key in the system keychain
src/defaultbrowser.rs  Default browser: ask the system, take you to where it is set (standard library only)
src/suggest.rs   address bar suggestions: what matches, the completion, recent searches, what may be sent, the engines' addresses and answers (standard library only)
src/translate.rs languages: the list, preferred-language rules, when to offer, the Google Translate requests and answers, the
                 state of a tab (standard library only, so it is tested on its own)
ui/lang.js       runs in every tab: navigator.language(s), spell check off, looks at the page language for the translate offer
ui/pagetr.js     runs in every tab: translates the text of the page in place when the browser asks (and puts it back)
ui/autofill.js   runs in every tab: finds login and address fields, reports a sent login, fills when the browser asks
ui/omnibox.html  the list under the address bar (suggestions while typing)
ui/pwpopup.html  the browser's own list of suggestions, its "Save password?" box and its translate box (like Chrome's)
ui/blocklist.txt the list of ad and tracker hosts (shared with the Android app)
ui/adhosts.txt   the big domain list for the Android app's network blocker (made by packaging/adhosts.py)
assets/          logo files (see below)
build.rs         Windows icon for the .exe
packaging/       Windows installer script (Inno Setup), macOS Info.plist, Linux .desktop file, used by the GitHub build
```

Each tab is its own web view, and the tab strip is one more. The menu is a small web view that is created each time you
open it, after the tab views, so it always sits on top of the page (a menu made once at the start ends up hidden behind
the page views that are made later). It closes when you click the page, the tab strip or another window, or press Esc.
Internal pages are served from `app://localhost/...` (`http://app.localhost/...` on Windows) and talk to Rust with
`window.ipc.postMessage`. Only those pages are allowed to send commands. The one exception is a web page telling the
menu to close, which can send exactly `{"cmd":"dismissMenu"}` and nothing else.

## Opening links from other apps (default browser)

- **Windows:** the installer registers RM Browser as a web browser for the current user (`Software\Clients\StartMenuInternet`,
  `RegisteredApplications`, the `RMBrowserURL` handler; all removed again on uninstall). After the next install or update
  it is listed in "Select an app to open this link" and in Settings, Apps, Default apps. Windows never lets a program make
  itself the default: pick RM Browser there (Default apps, search for RM Browser, set `http` and `https`).
- **Linux:** the `.desktop` file now has `Exec=rm-browser %U` and the `http`/`https` handler types.
- **macOS:** not done (it needs the URL types in `Info.plist` and a different way of receiving the link).
- A link given on the command line (`rm-browser.exe https://example.com`) opens in a tab in front. Only `http` and `https`
  addresses are taken (not `javascript:`, `file:` or flags). Each start is its own window: links do not go to a window that
  is already open.

## Default browser, passwords and autofill

Settings has two sections, laid out like Chrome's: **Default browser** and **Autofill and passwords**. What differs on the phone
is under "Android in Rust".

### Default browser

- **Make default** takes you to where the system keeps that choice, because no program can set it silently:
  - **Windows:** adds RM Browser to the list of browsers (so a copy not installed by the installer is listed too), then
    opens Settings on RM Browser's page under Default apps (`ms-settings:defaultapps?registeredAppUser=RM%20Browser`,
    Windows 11 with the April 2023 update or later; older ones show the whole list). Press Set default there. `.htm`,
    `.html`, `.shtml` and `.xhtml` files are offered too and open in a tab. The page asks Windows again when you
    come back to the window (it reads `HKCU\...\UrlAssociations\https\UserChoice` and `...\http\UserChoice` with `reg query`;
    it is the default when both are `RMBrowserURL`).
  - **Linux:** runs `xdg-settings set default-web-browser rm-browser.desktop`, and reads it back with `xdg-settings get`.
  - **macOS:** opens System Settings (Desktop and Dock) and tells you to set Default web browser. The page cannot tell
    whether it worked there and says so.
- It needs the installer entries from "Opening links from other apps" (RM Browser has to be listed as a browser first).

### Passwords

- **Where they are kept:** one file, `vault.bin` in the data folder (next to `state.json`), encrypted with
  ChaCha20-Poly1305 (the `chacha20poly1305` crate). The 32-byte key is random and is kept in the system keychain (Windows
  Credential Manager, macOS Keychain, the Linux secret service) under `rm-browser` / `vault-key`, never next to the file.
  The file layout is `RMV1` + a 12-byte nonce + the encrypted data (`src/passwords.rs`); every save writes a new nonce and
  swaps the file in whole. **Passwords and addresses are sent nowhere, except inside the cloud backup if you turn that on (below).**
- **Offer to save:** when you send a sign-in form, the browser keeps what you typed. If the next page has no password field
  any more (the login probably worked), a "Save password?" box appears at the top right with **Save**, **Never for this site**
  and **Not now**. A page that still shows a password field (a wrong password) gets no offer. If the same site and user name
  are saved with another password it says "Update password?". No offer in private tabs, for sites on the Never list, or
  when the setting is off. Two-step sign-ins (user name on one page, password on the next) are handled by remembering the
  last user name typed on that site for the tab.
- **Fill:** when you click or tab into a sign-in field of a site that has saved logins, a list appears under the field. It
  is drawn by the browser, **outside the page**, so the page cannot read it or click it. Nothing is filled until you click an
  entry. The list is not shown for a field the page focused by itself, or on sign-up forms (`autocomplete="new-password"`).
- **Which logins belong to a page:** the same scheme, host and port. `www.example.com` is another site than `example.com`.
  Only `https` sites (and `http://localhost`, `127.0.0.1` for people who build websites) can hold logins.
- **The Passwords page** (Settings, Autofill and passwords, Passwords, or `about:passwords`): search, **Show** (15 seconds),
  **Copy**, **Edit**, **Delete** (asks once more), **Add**, and the list of sites on **Never saved**. The passwords are not
  in the page until you press Show or Copy: the page asks the browser for that one password.
- **No password check before Show or Copy** (Chrome asks for your Windows password): anyone who can use the signed-in computer
  can open the Passwords page. Lock the computer when you leave it.
- **If the file cannot be opened** (the key is not in the keychain, the keychain is locked, the file is damaged) the
  settings show why, with **Try again** and **Start over** (deletes the file after a second click). The file is never
  replaced by a new key on its own.
- **Not done:** import and export, password strength or leak checks, passkeys, checking for the same password on many
  sites, filling into iframes (only the top page).

### Addresses

- Settings, Autofill and passwords, Addresses (`about:addresses`): add, edit and delete addresses (name, company, street,
  city, state, postal code, country, phone, email), stored in the same encrypted file.
- A list of them appears under a field **only when the field says what it is** with the HTML `autocomplete` attribute
  (`given-name`, `street-address`, `postal-code`, `email`, ...). Clicking one fills every such field of that form. Fields
  without that hint are never touched. A country or state drop-down is set when an option has the same text or value.
- Payment cards, identity documents and travel info are **not** part of RM Browser.

### How the page and the browser talk (security)

- `ui/autofill.js` runs at the start of every tab (top page only, `https` and localhost only). It sends `rmpw:{...}` messages
  (focus, hide, cred, loaded) and defines `__rmFillLogin` / `__rmFillAddr`, which cannot be replaced by the page.
- Rust uses a message only when the address the web view reports for the sender is the page the tab shows, and
  decides everything itself: it looks up the saved entries for that site, draws the list, and fills only after a click in
  its own list (`on_web_pw`, `do_fill` in `src/browser.rs`). A login is only ever filled into the site it was saved for
  (checked again when you click, and once more inside the page).
- **What a page can still do:** open the list at a field (it is only a list of user names), or make the browser offer to
  save a login it typed itself (you choose). It cannot read a saved password, or fill one, without a click of yours on the
  list. After you click, the filled value is in the page, as with any password manager.
- On Linux the web view reports the address of the top page for messages from frames inside it, so a frame could send the
  same two harmless messages as if it were the page.

- **A fix:** the check "is this one of the browser's own pages" used to test only that the address *begins with* the origin, so on
  Windows a web page at `http://app.localhost.example.com/` (an address an attacker can own) was taken for one, and could
  send commands such as revealing a saved password. It now requires the exact origin or a path, query or hash below it
  (`is_on_origin` in `src/textutil.rs`, 16 checks), and the same helper is used by every place that decides it. On macOS
  and Linux the origin is `app://localhost`, which a web page cannot open.

## Languages

Settings, Languages (the phone app has the preferred languages, used by its Translate panel).

**Preferred languages.** An ordered list (default `en-US`, `en`) with Add languages (a search box over 86 languages;
typing "Bengali" finds Bangla), move up, move down and remove (the last one cannot be removed). The list is used for:
- *What websites are told.* `navigator.language` and `navigator.languages` show the list in every web page, once the list is
  not the default one. On **Windows** the list is also passed to WebView2 as `--lang=` and `--accept-lang=` start-up options
  (so the Accept-Language header follows it) and takes effect after a restart: the card then shows **Restart now**. A list
  that was never changed adds no start-up options at all, so nothing changes for anybody who does not use this. macOS and
  Linux send the languages of the operating system (the web views there have no way to set them).
- *Translating.* A page whose language is not in the list (compared without the region: `en-GB` page, `en-US` list is fine)
  is offered a translation into the first language, or into the language chosen under "Translate into this language".

**Spell check.** One switch (on by default). Turning it off marks text fields "do not spell check" as you click into them, in
pages opened afterwards. The checking itself is the web engine's: WebView2 has no setting for it, so there is no Enhanced
spell check, no list of spell-check languages and no custom dictionary here.

**Google Translate** (like Chrome: the page is translated in place, at the same address).
- With the switch on, the page looks at its own language once after it has loaded: its `lang` tag and the script most of its
  text is in. The tag is not believed when the text is in another script (Bangla letters under `lang="en"`). Only the tag and
  the script name go to the browser (a message of under 100 bytes); the page text stays in the page until you translate.
- If the language is not yours and not on a list, a Chrome-style box opens under the toolbar and a **translate button**
  appears in the address bar (left of the star). The box has two tabs (the page's language and the language it is shown in),
  a three-dot menu (Always translate, Never translate, Language settings), "Choose Language to Translate to" (a list), a
  Translate / Show original / Try again button and the footer "Google Translate". The button is plain while the page can be
  translated, pulses while it is being translated, and is highlighted once it is. Click it to open the box again.
  An offer that appears by itself does not take the keyboard; one you open does.
- A language on the Always list is translated without asking (not in private tabs). Always and Never put the language on the
  lists on the settings page and switch on and off in the box (a tick shows when it is on).
- **Menu, Translate page** (or the button) opens the box for the page on show. In a private tab nothing is translated by
  itself, but you can translate by hand.
- *How:* `ui/pagetr.js` collects the text nodes of the page (and the `title`, `placeholder`, `alt` and `aria-label` values and
  the page title) and sends them to the browser in batches of about 3 KB. The browser asks Google Translate on a worker thread
  and gives the answers back, and the script sets them with `nodeValue` or `setAttribute`: **nothing is written as HTML**.
  The original of everything changed is kept, so Show original puts the page back exactly. Text that appears later (single page
  sites, endless scrolling) is translated too, through a MutationObserver, including open shadow roots. Code, `pre`,
  `textarea`, scripts, styles, `svg`, `translate="no"`, `.notranslate`, editable text and text with no letters are left alone.
  **Google sees the text of the page** (not the cookies or anything you type), and the settings card and the box say so.
- *The address used:* `https://translate.googleapis.com/translate_a/single?client=gtx&sl=..&tl=..&dt=t&q=..`, the free address
  the Google Translate page uses. It has no key and no promise: Google may limit it (the box then says so and the page stays as
  it was) or change it. The lines of a batch go in one request, joined by line breaks, and the answer is split the same way; if
  it does not line up, each line is asked for on its own. All of this is in `src/translate.rs` (`request_url`, `parse_single`,
  `align`, `translate_batch`), which is tested on its own with a pretend Google.
- *Limits:* one translation sends at most 600,000 characters (what appears later counts too); after that the page keeps what is
  translated and the box says part of it was left as it is. Batches the script makes are checked (lines, size) before anything
  is sent, a batch is only taken while a translation is going on for that tab and that page, and answers for an older page or
  an older translation are dropped.
- Not translated: addresses with a user name, local network names (`.local`, `.lan`, ...), IP addresses and the browser's own
  pages (the box then says why). A port is fine.
- The target and the Always and Never lists are saved with the other settings (and so backed up and restored with them).

### On the computer (address bar suggestions)

Windows, macOS and Linux have this list, with the rules in `src/suggest.rs` (ported, with their tests, from the removed Java phone app). The list is not part of the toolbar, which is only a bar high: it is a small web view of its own
(`ui/omnibox.html`) that opens right under the address field and sits on top of the page, like the list of saved logins. It does not take the keyboard, so you
keep typing in the bar. The toolbar (`ui/chrome.html`) only reports what is typed and which key was pressed; `src/browser.rs` makes the lines, keeps which one is
picked and puts text in the box (`on_omni`, `omni_move`, `omni_escape`, `on_suggest`).

- **Typing.** "you" becomes "youtube.com" with "tube.com" selected; the next key replaces it, Backspace removes it, Enter opens it. Nothing is completed after
  Backspace or Delete, when the caret is not at the end, while an input method is composing, or for text with a space.
- **Lines, in this order:** the site you typed or the completed one (with its title), up to three matching pages from your bookmarks and history, the line that searches for what you
  typed ("you – Google Search": the engine of Settings is named), then up to four suggestions from the engine, the part you did not type in bold. A site line shows the title and the address in
  the accent colour; a bookmark has a star, a search a magnifier. **Chrome's extra "entity" lines** (such as "YouTube – Video sharing company") and pictures of sites are not there.
- **Keys.** Down and Up go through the lines (and round: Down on the last line goes back to what you typed) and put each line's text in the box. Enter opens the
  line that is picked: a search line always searches (so "node.js" is a search, not the site), a site line opens that page. Esc closes the list and puts back what you
  typed; a second Esc puts back the page's address. Tab, a press anywhere else in the window, or the window losing focus closes it. A click on a line opens it.
- **Empty box.** Clicking the address bar on the new tab page (or emptying the box) lists your recent searches, read from the history.
- **What is sent, and when.** Only to the engine chosen in Settings, Search engine (Google `suggestqueries.google.com`, DuckDuckGo `ac.duckduckgo.com`,
  Bing `api.bing.com`, Ecosia `ac.ecosia.org`), 150 ms after the last key, over https only, no cookies, no redirects, 3 seconds at most, at most 64 KB, and an answer for older text
  is thrown away. **Nothing is sent** from a private tab, for anything that looks like a web address, for `about:`, `javascript:`, `file:` and similar text, for text
  with `@`, for text over 100 characters or with 12 or more digits. The sites from your bookmarks and history are listed whatever the switch says and never leave the computer.
  **Settings, Search engine, Address bar, Show search suggestions** (on by default, as in Chrome) turns the engine's part off.
- Tested here: the rules (`suggest-test.rs`, 205 checks: all of the Java app's `SuggestTest` and `SuggestSourceTest` cases plus the JSON reader), the list code of
  `browser.rs` compiled and run against stand-ins for wry, tao and serde_json (`omni-harness/run.sh`, 80 checks: typing, completion, arrows, Enter, Esc, clicks, other boxes open, late answers,
  private tabs, switch off, nothing sent for addresses), the toolbar's address field and the list page in Chromium (`omnibox-test.js`), and the Settings page (`pages-test.js`).

## Toolbar buttons (computers)

As in Chrome. The Android bar is not changed.

- **Reload** spins when pressed. While a page is loading it turns into **Stop** (a cross) and the tab shows a spinner. On
  Linux and macOS the page engine only reports a load once the answer arrives, so a load started by a link shows from then
  on; one typed in the address bar shows at once. If the engine never reports the end, both stop after a minute.
- **Downloads** appears after the first download since the browser started. It drops in, shows a turning ring and a moving
  arrow while a file is coming, then a full ring and a blue dot. Click it for the six latest files (**Open**, **Folder**) and
  **Show all downloads**. There is no percentage: the web view does not report how much has arrived.
- **Add-ons** (the puzzle piece) switches the built-in add-ons on and off, pauses them on the current site and opens Settings.
  The red number is how much was blocked on this page. Changed switches apply when the panel closes (the page reloads).
- While the ⋮ menu is open its button shows the logo, which spins in like a coin and sways (no movement when the
  system asks for reduced motion). Computers only.
- In a narrow window the sync button leaves the bar (it is still in the menu). In a very narrow one with tabs on the side,
  Home leaves too until the window is wider.

## Tab preview

Resting the pointer on a tab shows a card (`ui/card.html`, a view of its own, because the toolbar's view ends above the
page) with the title, the site and, for a tab that is not in front, a picture of its page (`src/thumb.rs`). The picture
is taken while the tab is on the screen: after a page loads and when the pointer reaches the tabs. It is kept in memory
only, never written to disk, and not taken of the browser's own pages. A tab that has not been on the screen since it
loaded has no picture. Windows and Linux only; on a Mac the card shows the title and the site. Not with vertical tabs.

## DevTools beside the page (Windows)

The web view engine can only open DevTools as its own window, so it cannot be docked inside the browser as in Chrome.
`src/devside.rs` watches for that window and puts the browser on the left of the screen and DevTools on the right; on
closing DevTools the browser goes back, unless it was moved meanwhile. Other systems are unchanged.

## Page menu, view source, QR code (computers)

A right-click on a page (not on a link, picture, video or text field) opens the browser's own menu: Back, Forward,
Reload, Save page, Print, reading mode, QR code, View page source (also Ctrl+U), Ad blocker, Inspect. Shift+right-click
gives the system's menu. The source is asked from the site again with the page's own sign-in (`src/pagetools.rs`); if
that fails, the page as it is now is shown. Save page writes only that HTML file, not the pictures. The QR picture is
made on the computer; nothing is sent anywhere.

The source page (`ui/source.html`) is coloured like Chrome's view-source, has Line wrap, and follows the browser's
theme. `href` and `src` values are links only when they lead to a web page. Sources over 1,000,000 characters and
files that do not start with `<` are shown without colours.

## Extensions page (computers)

`about:extensions` (menu, Extensions, or the add-ons panel) is laid out like Chrome's: search, My extensions / Paused
sites, a card per built-in add-on with Details and a switch (`pageExtensions` in `ui/pages.html`). Phones keep the
Extensions section of Settings.

## Notifications on Windows

WebView2 shows no question of its own for notifications: left unanswered, a page gets "denied". `src/permissions.rs`
asks in a message box on its own thread (the request is held with a deferral), remembers the answer in the Site settings,
and sets the web view profile from them on every navigation so `Notification.permission` is right. WebView2 shows only
notifications made while the page is open; push and service-worker notifications do not arrive.

## Smoothness

- The toolbar gets the whole state on every small change; `paint()` in `ui/chrome.html` replaces only what differs.
- `State::save` hands the file to a writer thread on computers (saves close together are written once; `State::flush`
  before exit). It writes beside the file and renames, so a crash leaves the old one whole.
- The advert-label search in `ui/addons.js` reads only newly added nodes.
- Windows: `layout()` sets WebView2's memory usage target to Low for the tabs behind and Normal for the one in front.
  Their scripts keep running (unlike `TrySuspend`).
- Windows: the request filter of `src/netblock.rs` is removed while the ad and tracker blockers have nothing to do
  (both off, or paused on the page's site), so those requests no longer wait for an answer from the browser.
- A tab's logo is sent to the toolbar once, under a key (`new_icons` in `src/browser.rs`, `logos()` in `ui/chrome.html`).

## Sign-in windows

Pages' new windows become tabs, except sign-in popups (`sign_in_popup` in `src/browser.rs`: Google, Apple, Microsoft,
GitHub, Facebook, and the empty window claude.ai may open first). Those are left to the web view, so `window.opener` and
the page's `window.open` result keep working.

## Claude usage tracker (add-on)

`ui/claudeusage.js`, switch `claude_usage`. It runs in the page on `https://claude.ai` only (top frame; also in the Ask
Claude side panel) and has no way to send the browser anything. It reads, with the page's own sign-in:

- `/api/organizations/{org}/usage` (session and week; often empty on a free account),
- the `message_limit` report at the end of a reply's stream (the free account's figures; kept in claude.ai's own
  localStorage until the reset time),
- `/api/organizations/{org}/chat_conversations/{id}` for the length estimate and the time of the last message (the
  prompt cache is taken to last one hour).

None of these is a published interface. No code from other usage trackers is used.

## Downloads

Settings, Downloads looks like Chrome's:

- **Location** shows the folder files are saved in, with a **Change** button. Change opens the system's folder window. Choosing
  the system Downloads folder again stores "no choice", so it keeps following the system. *Use the system Downloads folder*
  appears while a folder of your own is set.
- **Ask where to save each file before downloading**: off by default. When it is on, every download first opens a Save As
  window, starting in the saved folder with the suggested file name. Closing that window cancels the download. On Windows
  the download waits on a WebView2 deferral and the window is opened on another thread (`src/dlctl.rs`), so the browser
  keeps working meanwhile; on Linux and macOS the browser still waits for the window.
- **Show downloads when they're done**: on by default. When a download finishes, the Downloads page opens in a tab in the
  background (the page you are reading stays in front). If a Downloads tab is already open, it is just refreshed.
- **The Downloads page** (menu, Downloads, or `about:downloads`) is laid out like Edge's:
  - On the left: a search box and the file types (All files, PDFs, Documents, Apps, Images, Compressed files, Videos, Audio,
    Others, sorted by the file ending). On a phone-width window they become a row of chips above the list.
  - On the right: the files grouped by day (newest first), each on a card with its time and folder, **Open file** (opens
    it with the system's program; for a file that could run a program RM Browser asks *Open anyway* first), **Open containing
    folder** (selects the file in Explorer on Windows and in Finder on macOS, opens the folder on Linux), **Delete file**
    (deletes it from the disk for good, there is no recycle bin step; the card stays, struck through and marked *Removed*),
    and an **X** that removes the card from the list only.
  - **Clear all** empties the list (the files stay in the folder). A download that is still running shows a progress bar;
    one that failed or was cut off by closing the browser says *Download failed*.
  - Entries saved by older builds have no folder, so they show without the file buttons.
  - The page never sends a file path: it names an entry (name, folder, time) and the browser looks the path up in its own
    list, refusing names that are not plain file names.
- The folder is not part of a backup restore: a path from another computer means nothing on this one.
- File names from the web are cleaned first (no folders, no `<>:"/\|?*`, no trailing dots, no reserved Windows names).
- On the phone, Android's download manager saves the file to the Download folder; **Open file** on the Downloads page
  opens it with whichever app on the phone can.

How the windows are made (`src/dialogs.rs`, no extra crates): Windows runs a small PowerShell script (Windows Forms folder
and Save As dialogs, shown on top), macOS asks `osascript` (`choose folder`, `choose file name`), Linux uses `zenity` or, if
that is missing, `kdialog`. If none can be run, Change shows a message and "ask where to save" saves in the folder instead of
losing the download.

**Download button on videos** (`ui/video.js`, injected in every frame). A frame hands its request to the top page. A
video that is one `http(s)` file is fetched by the browser (`src/video.rs`; on Android by the download manager); a video
the page holds as a whole `blob:` is saved by the page itself (computers).

**Streams.** For a Media Source or `.m3u8` video the script sends the playlists the page has loaded. `src/hls.rs` picks
the longest, then the best quality that carries its own sound, and joins the pieces into a `.ts` or `.mp4` file. On
Android this runs in the app (keep it open until it ends) and the file is then copied to Downloads. Not saved, on
purpose: YouTube and anything encrypted (any `EXT-X-KEY`). Not saved yet: live streams, sound in a separate playlist,
DASH (`.mpd`), and pages whose playlist address does not contain `.m3u8`.

Any script of a page can send the same message, so: only `http(s)`
addresses, always a video file name, one request a second, and on computers the answer must be a video. Cookies go only
to the video's own host.

## Ask Claude

A button reads the page's title, address (without query or fragment), selection or text, and puts a ready message on
the clipboard. The person pastes it into claude.ai and sends it. On computers claude.ai is a second web view beside the
page, with no IPC handler and none of the browser's scripts; on Android it opens in a new tab. The browser sends
nothing to the chat by itself, uses no API key, and does not click or type on pages. It is not made by or affiliated
with Anthropic.

## Menu for selected text

Computers: `ui/selmenu.js` sends only where the right-click was. The browser reads the selection and shows the menu in
its own web view, so a page cannot press its items. Text fields, links away from the selection, frames and pages with
their own menu keep the usual one, as does Shift + right-click (a right-click away from a selection opens the page
menu below). "Inspect" needs wry's `devtools` feature (on macOS this
uses a private API, which the Mac App Store does not accept). Android: `MainActivity.onActionModeStarted` adds the
actions to the system's selection bar.

## Site settings and notifications (computers)

Settings has **Site settings** (what websites may use, and a list of sites you allowed or blocked) and **Notifications**.
What can be set depends on what each system's page engine lets an app decide:

| | Location | Camera | Microphone | Notifications |
|---|---|---|---|---|
| Windows (WebView2) | yes | yes | yes | yes |
| Linux (WebKitGTK) | yes | yes | yes | yes |
| macOS (WebKit) | no | yes | yes | websites cannot send them |

- Only `https` pages (and `localhost`) are ever given any of these.
- A site you set to Allowed or Blocked is not asked about. Other sites follow the default: *Ask first* or *Blocked*.
- **The question.** Linux: RM Browser asks, with *Remember my choice for this site*. Windows and macOS: the page engine
  asks, and the answer is not kept by RM Browser, so set a site to Allowed to stop being asked.
- Windows: if you answered such a question in an older build, WebView2 may still hold that answer, and it wins.
- The computer's own privacy settings must allow location, camera and microphone too. Location and camera on Linux also
  depend on what the distribution has installed (GeoClue, GStreamer).
- A site can notify you only while one of its pages is open. **System notification settings** opens the system's page on
  Windows, GNOME and KDE.
- Code: `src/sites.rs` (the rules), `src/permissions.rs` (the web view side).

## Add-ons

These are built into the browser. You cannot install Chrome Web Store extensions: that needs the whole Chrome extension
system (manifests, background workers, the `chrome.*` APIs), and the web view this browser is built on does not have it.
Settings, Extensions says this too. Possible later step: your own small user scripts (a `.js` file that runs on sites you pick).

| Add-on | What it does | Default |
| --- | --- | --- |
| Ad blocker | Stops requests to known ad hosts, hides empty ad boxes, and skips video ads on YouTube | on |
| Tracker blocker | Stops known tracking scripts and pixels (the same switch as Privacy, Block trackers) | on |
| Pop-up blocker | A page cannot open a window unless you just clicked or pressed a key | on |
| Hide cookie pop-ups | Hides common cookie banners with CSS (it does not click "accept" or "reject") | off |
| Dark pages | Turns light pages dark. Pages that are already dark are left alone | off |

**How it works.** `ui/blocklist.txt` lists hosts (`doubleclick.net`) and address rules (`google.com/pagead`) under `[ads]`
and `[trackers]`. A host rule blocks that host and its subdomains, but only when a page from *another* site asks for it,
so a site's own files are never blocked by host. An address rule applies on any page. Edit the file to add or remove
entries. Nothing is blocked by a whole-site rule such as `google.com` or `youtube.com`.

- **Windows, macOS, Linux:** `ui/addons.js` is a script that runs at the start of every web page. It wraps `fetch`,
  `XMLHttpRequest`, `sendBeacon` and the `src`/`href` of script, image, frame and media elements, and removes ad and tracker
  tags that appear in the page. The settings are put into each tab's start script when the tab is made.
  **Changing a setting reloads your open web pages the next time you switch to them** (the current page reloads at once
  when you pause or resume a site). Private tabs are not rebuilt, so they keep the settings they were opened with.
- **Phone:** the Rust app runs the same script (see "Android in Rust") and also blocks requests themselves, before they
  are sent. `AdBlock.java` wraps wry's `WebViewClient` (and covers service workers) and asks `adblock.rs` about each
  request. `adblock.rs` uses `ui/blocklist.txt` plus `ui/adhosts.txt`, about 86,000 domains from
  [StevenBlack/hosts](https://github.com/StevenBlack/hosts) (MIT). A site's own requests are let through (address rules still
  apply), and paused sites and the Microsoft sign-in pages are left alone. A page you open yourself is not blocked; a page
  that redirects by itself to a listed domain, or anything under `[popups]`, is. The list only changes when the app is
  updated. To refresh it, download the `hosts` and `license.txt` files of that project and run
  `python3 -I packaging/adhosts.py hosts license.txt`. Requests blocked this way are not counted in the menu.
- **YouTube:** the script also removes the ad entries from the data the player reads.
- **Pause on this site** keeps a list of sites (`addon_off_sites` in the saved data). A paused site also covers its
  subdomains. The list is cleaned when it is loaded, because it ends up inside a script.
- The count in the menu is the number of requests and tags that were stopped on the current page.

**What it cannot do (be honest about this):**

- On computers the blocker is a script, not a network filter. A script that is written straight into the page's HTML (for
  example `<script src="https://ads.example/x.js">`) can still start loading before the script can look at it. The
  element is removed, but the request may already have gone out, and a static script tag may still run. Ads that load
  later from JavaScript are stopped. A full fix on Windows needs the WebView2
  resource-request hook, which `wry` does not offer yet.
- On computers it is not as complete as a big list such as uBlock Origin's: `ui/blocklist.txt` is small (the large list
  is used by the Android app only). Some ads and some anti-ad-block walls will get through.
- Ads served from a site's own address (as on Facebook) cannot be blocked by domain.
- Skipping YouTube ads is best effort. YouTube changes its page often, so it may stop working until the script is updated.
- Dark pages is a colour trick (invert, then flip the hues back, with pictures and video turned the right way again).
  It is fine for text pages and looks odd on some sites. Turn it off for those with Pause, or switch the add-on off.

**Ad boxes.** `ui/addons.js` also hides a box that says "Ads by Traffic Factory", and the video button is not put on a
video that is itself a link (adverts usually are).

**Ads on computers.** `src/adblock.rs` decides for both. New tabs a page asks for are refused when they lead to an ad
network or an ad's landing page; a tab is not taken to a pop-up network's serving address (an address that is only the
site's name, as typed by a person, still opens). On Windows `src/netblock.rs` also stops ad and tracker requests,
frames included. Linux and macOS have no request blocking. Run on Linux for pop-ups; the Windows module was only
type-checked, never run.

## Logo and icons

| File | Used for |
| --- | --- |
| `assets/rm-browser.png` | 512 px shield, transparent background. Use it for a Linux `.desktop` file or a macOS `.icns` |
| `assets/icon.ico` | Windows `.exe` icon (16 to 256 px), also the installer icon |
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
| `RM-Browser-Setup.exe` | Windows 10/11. A normal installer: no administrator prompt, installs for you, adds a Start menu entry and an entry in Settings, Apps. Needs the WebView2 runtime (built into Windows 11) |
| `RM-Browser-macos-universal.zip` | macOS 11+, Apple silicon and Intel. Not notarized, so the first time right-click the app and choose Open |
| `RM-Browser-linux-amd64.deb` | Debian, Ubuntu, Mint: `sudo apt install ./RM-Browser-linux-amd64.deb` |
| `RM-Browser-linux-x64.tar.gz` | Other Linux: unpack into `/usr/local` or run the program inside |
| `RM-Browser-android-rust.apk` (or `-test.apk`) | Android 10 or newer. See "Android" |
| `update.json` | The list the browser reads to find updates. Not for you to download |

For a numbered version, push a tag such as `v0.1.0`. The build then makes a release with that name too.
Run it by hand any time from **Actions, Build RM Browser, Run workflow**.

The Windows installer is not signed, so the first time you open a downloaded copy Windows SmartScreen may say
"Windows protected your PC". Choose **More info, Run anyway**. (Updates the browser downloads itself do not show this.)
Uninstalling leaves your bookmarks and settings in your user data folder on purpose, so a reinstall or a cloud restore brings them back.

If Apply Update says it has no permission to push, open **Settings, Actions, General, Workflow permissions** and choose
**Read and write permissions**.

The first run is also the first real compile of this code, so expect it to fail once or twice. Open the red job, copy the
error text and send it over.

## Updates

The release called **latest** is the update channel. Every build replaces it, and it holds `update.json` with the build
number and a SHA-256 for each file. The GitHub build also bakes its own build number and repository name into the
program, so an installed copy knows what to ask for. A copy built by hand (`cargo build`) has neither and says so.

What the browser does:

- Checks about every 6 hours (first check 20 seconds after it starts), and when you press **Check for updates**
  under Settings, **About RM Browser**.
- With **Download updates automatically** on (the default), it downloads a newer build quietly and checks the SHA-256.
  A file that does not match is deleted.
- A dot on the menu button and **Restart to finish updating** in the menu tell you it is ready. Your open tabs are
  saved and opened again after the restart.
- **Restart to update on idle** (off by default): when the window is not in focus and untouched for 10 minutes, it restarts by itself.

How each system installs it:

| System | What happens |
| --- | --- |
| Windows | Runs `RM-Browser-Setup.exe` silently (`/VERYSILENT`). It replaces the files in place and starts the browser again |
| macOS | Swaps the `.app` for the new one and opens it. The old one is put back if anything fails. Needs the app in a folder you can write to (Applications is fine) |
| Linux | A `.deb` is installed by the system, so the browser cannot replace itself. The About page shows a download link instead |

Things to know:

- **The repository must be public.** The browser downloads without signing in, so a private repository gives
  "No published build was found".
- To turn updates off for a build, build it without `RM_UPDATE_REPO` (that is what happens with a plain `cargo build`).
- The phone app updates itself too; it needs your own signing key, and on some phones Android asks you to confirm each
  install (see "Android in Rust").
- The macOS swap and the Windows silent install have not been run on a real computer yet.

### iPhone

There is no iPhone version. An iPhone app needs its own Swift project, and an iPhone only installs apps signed with an
Apple developer account (or re-signed with a tool such as Sideloadly, which needs a computer). The build does not try.

## Known limits

- Not compiled or run yet (see below)
- The phone app (`android-rust/`) is a first version: see "Android in Rust" for what it lacks
- Chrome options that are not here: font size and custom fonts, side panels, split view, tab groups, memory use
  on the hover card, and choosing a colour theme from a store
- Updates are one channel (the newest build), with no "stable" and "beta" choice and no way to go back to an older build
- No find-in-page, no share, no desktop-site switch
- Back and Forward buttons are always enabled
- Backup frequency and "Wi-Fi only" are saved but nothing schedules backups yet. Use **Back up now**
- The add-ons are built in. Chrome Web Store extensions cannot be installed (see "Add-ons")
- HTTPS-only upgrades only addresses typed in the address bar
- Passwords and addresses stay on the device (encrypted) and are never backed up. There is no import or export of passwords
- Languages: no display language for RM Browser's own menus, no Enhanced spell check, no spell-check language list and no
  custom dictionary. Translation is Google's page proxy
- There is no iPhone version, and the BSDs are not wired up
- Restoring merges bookmarks and history by address and replaces settings

## Unverified

- **DevTools beside the page** (Windows) was type-checked on its own here and never run.
- **Tab preview** was run here on Linux on a virtual screen. The Windows capture code was only type-checked on its own
  (not as part of a Windows build) and never run.
- Site settings on computers: the Linux question, Block and Allow were run here with location only, on a virtual screen.
  Camera, microphone and notifications were not tried on Linux. The Windows code was type-checked but never run, and the
  macOS part was never compiled on a Mac.
- **Open file** has not been tried on a real computer or phone.
- **The new toolbar buttons** were run here on Linux on a virtual screen (stop a slow page, one download, a switch in the
  add-ons panel). The Windows code was type-checked but never run, and nothing was run on macOS.

**Links, default browser, downloads and website permissions on the phone (new):** the Rust decisions are tested on the
build computer with stand-ins for the phone; the Java was only compiled against hand-written stand-ins for Android's classes.
None of it has run on a phone.

**Passwords, OneDrive backup and self-update on the phone (new):** the same: Rust logic tested here, Java only compiled
against stand-ins, nothing run on a phone. What I am least sure of: whether Android's web view runs the autofill script and
its channel on real sites; the Keystore key; whether the sign-in still reaches the app while your web browser is in front;
and Android's install question (some phones, Xiaomi among them, add their own warning or block it until allowed).

**Android in Rust (new):** this is the least tested part of the project. `rules.rs` (about 385 checks) and the page-side bar
(`phone-bar.js`, 106 + 139 checks in a desktop browser at phone width, including the secret and look-alike-page cases) ran here.
`logic.rs` (54 tests: who may send which message, tabs, history, bookmarks, settings, restart, links, downloads,
permissions, passwords, backup, updates) runs here with the real serde, chrono, dirs and rand, and stand-ins for tao and wry. `app.rs` can only be
type-checked here against stand-ins for tao and wry, so the GitHub build is the first real compile of any change to it or
to the Java. One GitHub build has been seen: the Rust library built and the Kotlin step failed (since fixed). Nothing has
been run on a phone. If the build fails, open the red step of **Android (Rust)** and send the error text. What I am least sure of:
- the `android_binding!` lines in `app.rs` (arguments and the `Rust` object name), taken from how Dioxus uses wry 0.55+ and tao
  0.35+: a wrong one shows as a build error or as "UnsatisfiedLinkError" in the emulator log;
- whether wry on Android runs the two start-up scripts (the bar and the add-ons) at the start of every page and in that order,
  whether `evaluate_script` reaches a web page when it has just started, and whether Android's web view takes the CSS `zoom` on
  the `<body>` (Chromium does; only tested here in desktop Chromium, as is the dark filter with the fixed bar);
- the Kotlin files wry writes: the Gradle libraries I listed were too few. The first GitHub build (21 December) built the Rust
  library (Gradle packed `librm_phone.so`), so the `android_binding!` and wry/tao calls compiled, and then the Kotlin step
  stopped on two things that were missing: the `BuildConfig` class (`buildFeatures { buildConfig true }` now) and
  `ProcessLifecycleOwner` (`androidx.lifecycle:lifecycle-process` is now a dependency). Nothing after that step has run yet;
- whether wry reports page-load and title events and the address of the sender on Android, and whether `evaluate_script` and
  `load_url` work from the event loop thread (the log of the emulator job shows "page finished ..." lines if they do);
- `ndk_context` is not set up (tao 0.35 stopped doing it); nothing here uses a crate that needs it, but if the app stops at
  start with a message about it, that is the cause;
- whether an initialization script runs at the start of every page on Android (the bar waits for the page, so a late start
  only means it appears a moment later), whether the keyboard opens when you tap the new tab page's search box (the page asks
  the bar to open its box by message, not directly from your tap), and the look of the bar on a real screen;
- that the saved data goes to the app's folder (`XDG_DATA_HOME`, set in `MainActivity.kt` before the library starts).
The emulator job answers some of these without a phone: it fails if the app does not start, crashes, or does not load the
new tab page. It cannot see the bar or try a tap.

**The Rust app's menu (new):** the rows, the order, the scrolling, Find in page (with Chromium's highlight list), Reading mode,
Listen (with a pretend `speechSynthesis`), Desktop site, groups, private tabs and the Translate panel ran in desktop Chromium at
phone width (`phone-menu-test.js`), and the app side (private tabs not in the history or the next start, groups kept, pausing,
translation) ran in the `logic.rs` tests; I broke ten of those rules on purpose and the tests caught every one. **None
of it ran in Android's web view or on a phone, and the Rust was never compiled with the real wry.** What I am least sure of:
- **Listen:** that Android's web view has `speechSynthesis` and a voice for the page's language. The pretend one in the test
  proves only the logic (pieces, pause, stop, errors);
- **Find in page** and **Reading mode** need `CSS.highlights` and constructed style sheets (Chromium 105 and later) and the
  reading view is a `position: fixed` layer: whether the bar stays on top of it in the real web view, and whether the highlight
  list is there in an old Android System WebView (then the match is only selected);
- **Desktop site:** tried only in a phone-sized Chromium here; the Java that changes the user agent was compiled against
  stand-ins, not Android, and never run on a phone;
- **Translate:** Google's service was not called from here (the tests use made-up translations);
- **Back/Forward** use the shared history of the one web view (see above), and Android's own Back key already does the same;
- whether a tall menu with 17 rows is comfortable on a real screen, and whether the keyboard of the find box behaves (the box is
  re-created when the app sends a new title, and takes the cursor back at once; if the keyboard flickers, tell me).

**Computer versions:**

These are the calls most likely to need a small change when you first build, because their exact
shape depends on the `wry` / `tao` version:

- `WebViewBuilder::with_incognito`, `WebView::zoom`, `WebView::print`
- `WebView::load_url`, `evaluate_script`, `set_bounds`, `set_visible`, `focus`, and `with_bounds` on the builder
- `build_gtk` on Linux and `build_as_child` elsewhere
- `with_new_window_req_handler`, `with_download_started_handler`, `with_download_completed_handler` (new: `Fn(String, Option<PathBuf>, bool)`), `with_on_page_load_handler`, `with_document_title_changed_handler`
- `tao` user events (`EventLoopBuilder::with_user_event`, `EventLoopProxy::send_event`)
- `keyring` 3.x feature names
- Updates: `ureq` 2 `AgentBuilder` timeouts, `Response::header` and `into_reader`, `CommandExt::creation_flags` on Windows
- No title bar on Windows (this is new and the most likely thing to need a fix): `with_decorations(false)` with
  `with_undecorated_shadow(true)`, moving the window with `Window::drag_window`, resizing with `Window::drag_resize_window`
  from the thin frame, and `set_minimized` / `set_maximized` / `is_maximized` for the buttons. `tao` does not give an
  undecorated Windows window its own edge resizing, so the resize handles are in the toolbar page. Things to look for:
  the window does not move or resize, the maximized window runs a few pixels past the screen edge or sits under the
  taskbar, the drop shadow or rounded corners look off, or double press does not maximize. Any of these: turn on
  **Use system title bar** in Settings and tell me which one it was
- Add-ons (new): `with_initialization_script` is now called twice per tab (the old page script, then the add-on script) and
  the add-on script has to run in the page's frames too; a stale tab is rebuilt (a new web view with the same id) when you
  switch to it, so check that the page reloads, the right tab ends up shown, and the address bar keeps its text. Also check
  that the blocked count in the menu goes up on a page with ads, and that **Pause add-ons on this site** reloads the page
  with ads back. The script was tested in a desktop browser against test pages, not inside the real window
- **Restart now** (Languages): never run on a real computer. It waits for this program to exit and starts it again (Windows
  uses PowerShell; check it on a path with spaces).
- Sign-in and the default-browser entries (new): that **Connect** opens the system browser and the sign-in completes (it did
  on the computer that reported the problem, in the build before the tab was added). The tab sign-in is known to fail
  there with `server_error`. If it fails the same way in the default browser, the dialog now shows Microsoft's full
  reason: send that text. The Inno Setup `[Registry]` entries were written from Microsoft's documentation and never run:
  after installing, RM Browser should appear in Settings, Apps, Default apps. If it does not, tell me what Windows shows
- Downloads page (new): the Rust is not compiled. Never run on a real system: `explorer /select,` (Windows) and `open -R`
  (macOS) for **Open containing folder**, the permanent **Delete file**, and the way a finished or failed download is matched
  to its card (by the path `wry` gives to the completed handler, else the oldest running one). If a card stays on
  *Downloading* after the file is done, or a failed download shows as done, that matching is the place to look. The page
  itself was tested in a desktop browser at normal and phone width
- Tabs opened only for a download (computers): a tab a page opened (`target=_blank`, `window.open`) that starts a
  download before showing anything leaves the tab row, and `window.close()` closes such a tab. Its hidden web view is kept
  until the download has ended (`park_tab` in `src/browser.rs`). Tried on Linux against a test site; not on Windows or macOS
- **Ask where to save** on Windows (the download on hold while the Save As window is open): compiled for Windows, never
  run there
- Downloads **Pause, Resume, Cancel** (Windows only, `src/dlctl.rs`): compiled for Windows, never run there. The module adds a
  second `DownloadStarting` handler to reach WebView2's download operation, and on Windows it, not `wry`, says when a
  download has ended (a pause looks like an interruption). Things to look for: a download that stays on *Downloading*
  after the file is complete, a paused one shown as failed, and Resume on sites that need a sign-in
- **Download button on videos**: run on Linux against test pages, and the script in Chromium. Never run on Windows, macOS
  or a phone, and not tried on real video sites. There is no setting to turn the button off
- **Tab logos**: run on Linux only, with test logos
- **Menu for selected text**: run on Linux only. The Android selection bar (including the Kotlin line that adds it)
  has not been compiled or run
- **Ask Claude**: the panel and copying were run on Linux, where claude.ai itself only got as far as its security
  check. Signing in and chatting were not tried anywhere; neither were Windows, macOS or a phone
- **Stream saving** (`src/hls.rs`) and the Traffic Factory box rule: run on Linux against a test stream and test pages
  only. Never run on Windows, macOS or a phone, or on the sites they were reported on
- Downloads **Rename** (computers only): the ⋮ menu of a finished file. The name rules and the "never write over another
  file" check are in `src/files.rs` with unit tests; it has not been run on a real Windows or macOS system
- Downloads settings (new): the Rust is not compiled, and the windows were only tested on Linux against fake `zenity` and
  `kdialog` programs (chosen, cancelled, failing, missing, a window that never closes). **Never run:** the Windows PowerShell
  folder and Save As windows, and the macOS `osascript` ones. Things to look for: **Change** or the Save As window does not
  appear, appears behind the browser, or the chosen path comes back wrong (spaces, non-English letters). The Save As window is
  shown from inside the download callback, so the browser window waits (and Windows may label it "Not Responding") until that
  window is closed. Also check that the suggested file name is the real one (it is taken from the path `wry` gives the
  download, then from the address), that closing Save As cancels the download without leaving a half file or an entry in the
  list, that a file saved with another name shows that name, that a finished download opens the Downloads page in the
  background without taking the screen, and that `with_download_completed_handler` fires once per download
- Default browser, passwords and autofill (new). **The Rust is not compiled**, and it adds the `chacha20poly1305` 0.10 crate:
  if the build stops at `vault.rs`, the calls most likely to need a change are `Key::from_slice`, `Nonce::from_slice`,
  `encrypt` / `decrypt` and `keyring`'s `get_password` / `set_password` / `Error::NoEntry`; in `browser.rs`,
  `WebViewBuilder::with_focused` (the list under a field must not take the keyboard from the page) and `evaluate_script`.
  What was tested: the rules (`passwords.rs`, 99 checks) and the Default browser readers (`defaultbrowser.rs`) on their own;
  `ui/autofill.js` in Chromium against test pages (focus messages, the user-gesture rule, filling logins and addresses, the
  page trying to replace the fill function, capturing a sent login, two-step sign-ins); the settings sections, the Passwords
  and Addresses pages and the popup page at normal and phone width. **Never run:** the encryption and the keychain (nothing
  here has the crates), the real list under a field (its position under the field, whether a click on it reaches the
  browser without moving the keyboard focus away, and that it closes when you click the page, press a key in the field or
  go to another page), the "Save password?" box on a real sign-in (the guess that a page with no password field means the
  login worked), `req.uri()` giving the address of the page that sent the message, filling into sites built with
  React or similar (the fill sets the value the way the browser does and sends `input` and `change`), `ms-settings:defaultapps`
  and the `reg query` / `xdg-settings` calls, and the Windows keychain with a 32-byte key. Things to look for first: a sign-in
  field that shows no list although a login is saved; the list in the wrong place on a zoomed page; a "Save password?"
  box that never appears, or appears after a failed login
- Languages, spell check and Google Translate. **The Rust is not compiled.** In `browser.rs`, the Windows-only
  `with_lang_args` uses `wry::WebViewBuilderExtWindows::with_additional_browser_args` (the trait path and the method name
  came from `wry`'s documentation and were never compiled here); every web view is built through `with_lang_args`, so all of them
  get the same options, which WebView2 requires. Never run: whether WebView2 accepts `--lang=` and `--accept-lang=` (if the
  Accept-Language header does not change after a restart, that is the first thing to look at; `navigator.languages` is set by
  a script either way); whether its spell checker works at all in text fields and honours `spellcheck="false"` set on focus;
  the main menu's height (650, was 610) on a small window; and the page-language guess on real pages.
- **Translating in place** (new): never run against Google. The address and the answer format (`translate_a/single` with
  `client=gtx`; the answer is a list whose first element is a list of parts, each with the translated text first) come from
  other people's documentation and could not be tried here, because this computer cannot reach Google. Things to look at first:
  does a request get a 200 answer and not a 403 or 429 (the user agent is set in `google_get` in `browser.rs`); do the lines of a
  batch come back as lines (if not, translation still works but makes one request per line and is slow: look at
  `translate_batch`); does a long Bangla page translate in a few seconds (a Bangla letter is 9 bytes in an address, so a batch
  holds about 330 of them); does the in-place script cope with YouTube and similar pages that rewrite their text all the time
  (it translates changes again from memory, and stops after 300,000 changes). Also never run in a real window: the translate
  box's position, focus and closing, that `evaluate_script` reaches the page of a tab in the background, and that the page
  script's first message ("a new page began") arrives before anything else. If `window.ipc` is not there that early the
  second message (on `DOMContentLoaded`) does the same job. Tested: `translate.rs` on its own (the list, tags, the preferred
  list, page language, when to offer, the request address, the JSON reader including Google's short form with empty elements,
  reading answers, putting lines back, the batch with a pretend Google including the one-by-one fallback and failures, and what
  is known about a tab), `ui/pagetr.js` in Chromium with a pretend browser (text, white space, attributes, skipped elements,
  nothing written as HTML, order and batch sizes, duplicates, very long text, text that appears later, show original,
  failing, skipping, shadow roots, odd text, a page of 9,000 pieces in 150 ms), the box (every state, the menu, the list, keyboard
  and focus, 300 pixels wide), the address-bar button and the settings page.
- **Computers: address bar suggestions** (new). **Never run on Windows, macOS or Linux, and `browser.rs` was never built with the real `wry`, `tao` and `ureq`
  crates in this work** (the GitHub build does that). The rules and the list code were tested against stand-ins (see "On the computer (address bar suggestions)"). What was never tried:
  that the list's web view really leaves the keyboard in the address bar on each system (it is made with `with_focused(false)` like the list of saved logins; if a system gives it the focus
  anyway, typing stops after the first letter; the one place to look is `omni_show`), that it opens under the field in the right place with the system's display scaling, with tabs on the side and without a title bar,
  that it appears fast enough on Windows (a web view is made when the first letter is typed), that clicking a line works while the toolbar holds the keyboard, that each of the four engines answers in the shape
  the code reads (never asked from here: the computer used for this work has no internet), and the look in the dark theme and with Windows high contrast. If the build stops with a message about
  `ureq`, look at `suggest_get` in `src/browser.rs` (`AgentBuilder::redirects`, `Response::into_reader`).
- Layout with tabs on the side (the toolbar view covers the whole window and the page views sit on top of it) and the
  bookmarks bar that appears only on the new tab page (the page area is resized when the address changes)
- Ctrl+Tab: pages tell the browser about the key through a small script. A web view may keep Ctrl+Tab for itself on
  some systems, in which case the keyboard shortcut does nothing but the tab list and buttons still work
- The menu fix itself (a menu web view made on open, on top of the tab views) was worked out from how Windows and macOS stack
  child web views, not tested on a real window. If the menu still does not show, say which system and what happens

`Cargo.toml` pins `tao 0.37` and `wry 0.56`. If a method is missing, check its docs on docs.rs for that version.

## Facebook videos

The player takes a video in pieces (its address is a `blob:`), but the page's data lists it as one MP4 as well:
`progressive_urls`, or the older `browser_native_hd_url` / `playable_url` names. `ui/video.js` (facebook.com only)
reads the video's number from the player's React properties or from the address, then looks for a file listed under
that number: in the page's JSON blocks, in the answers to the page's GraphQL requests, and last on
`/watch/?v=<number>`. Only `https://*.fbcdn.net/....mp4` is accepted, and never a file listed under another number.
Facebook changes these names from time to time; when it does, the button says the video streams in pieces again.

## Notification question

`src/permissions.rs` holds the web view's request and `Browser::show_note` shows "site wants to show
notifications" (`ui/bubble.html`, kind `notify`) under the address bar, on Windows and Linux. It belongs to its tab,
stays through clicks elsewhere, and is dropped without an answer when the page is left or the tab closed.

## Settings tab and tab icons

`Browser::open_internal` brings an open Settings (or Extensions) tab to the front instead of making a second one.
Tabs of the browser's own pages show a gear, a puzzle piece or RM's logo (`tabIcon` in `ui/chrome.html`). "Default
browser" is listed in a computer's Settings only while RM Browser is not the default.

## Site menu

A web page has a button before its address (`#siteBtn` in `ui/chrome.html`; a warning sign for http). It opens
`ui/bubble.html` (kind `site`): how the page is connected, cookies and site data, and Site settings for the site.
"Delete site data" removes the cookies the page can read, then its storage, databases and caches from inside the
page, and loads it again. On Windows a host whose certificate was refused is remembered for the run
(`permissions::bad_certificate`), so that the menu does not call it secure. Computers only; the Android app has no
such menu yet.

## Tabs, like Chrome

- The tabs share the strip and get narrower as more are opened (`fit()` in `ui/chrome.html`); narrow ones show the icon
  alone, the tab in front keeps its close button.
- Right click on a tab: a menu of its own (`ui/context.html`, `tab_do` in `src/browser.rs`).
- Tabs are moved by dragging. Pinned tabs stay at the front and are opened again at the next start (`pinned_tabs`).
- Ctrl+T, Ctrl+W, Ctrl+Shift+T and Ctrl+1 to 9 (Command on a Mac): `TAB_KEYS_JS`. It keeps the web view's own message
  function from before the page's scripts, carries a secret of its own, and takes real key presses only.
- Not there: muting a tab, dragging a tab out into a new window, and the back/forward history of a duplicated or
  reopened tab.

Moving between Settings sections loads no page, so on computers the page reports its `#section` (cmd `at`) and
`settings_at` in `src/browser.rs` puts it in the address bar.

## PDF editor

`about:pdf`, computers only: the main menu, or Extensions (where it can be switched off; `pdf_editor`).

- Files in `ui/pdf`: `editor.html`, `editor.mjs`, pdf.js 6.4.299 (draws the pages) and pdf-lib 1.17.1 (writes the copy),
  both copied unchanged from their npm packages with their license files. To update one, copy the new files over, run
  `packaging/licenses.py` (change the version written in it) and test opening and saving.
- **It has an origin of its own** (`rmpdf://localhost`, `http://rmpdf.localhost` on Windows; `serve_pdf` in
  `src/browser.rs`), because it reads files from anywhere. It gets no page secret, cannot read the other pages of the
  browser, and its policy (`PDF_POLICY`) allows no inline script, no `eval` and requests to its own origin only. Keep it
  that way. The page scripts in `ui/*.js` skip `rmpdf.localhost` as they skip `app.localhost`.
- **Files of the computer** (`src/pdffile.rs`): a path given on the command line ("Open with"), typed in the address bar
  or chosen in the system's file window gets a random token. The editor reads the file at `/pdf/file?t=…` and "Save"
  sends it back with the token (`rmpdf:` messages), so the page can name no other file. It is written beside the old file
  and renamed over it, and not at all if another program changed it meanwhile. A file dropped on the page has no path:
  only "Save copy" is offered. Windows lists RM Browser under "Open with" through the entries in the installer (and
  in "make default"); Linux through `MimeType` in the `.desktop` file; macOS through `Info.plist` and `Event::Opened`.
- **Edit text**: `lines.mjs` groups what pdf.js reads into lines; on saving, `strip.mjs` takes exactly those letters out
  of the page's content streams (keeping everything else where it is), deletes what nothing points to any more, and the
  new text is written in a standard font that looks alike. Text that cannot be measured, or is invisible (scans with
  OCR), is covered instead.
- **Text styles** (`text.mjs` breaks lines and places them, for the screen and for the saved file alike): a drag with
  the Text tool makes a box in which words wrap; alignment without one uses the page between its margins. Arial,
  Times and Courier are written as real text with the standard fonts; another font of the computer as a picture.
- **Edit picture**: `pictures.mjs` finds the pictures in pdf.js's drawing steps and does the sums for turning, flipping
  and cutting. A picked-up picture is an item; the page is drawn without its original (`operationsFilter`), and on saving
  `strip.mjs` takes that drawing step out and the picture's own data is drawn again, not re-compressed. It is drawn on
  top of the page, so text that lay over it ends up behind it. Slanted pictures, tiny ones and one-color stencil masks
  are not offered; inline pictures are re-encoded.
- **Eraser**: a click removes what was added (a changed line goes back to the original). A drag on the page paints in
  the paper colour sampled there. Like "Cover", it hides and does not remove.
- What is added to a page is kept in the page's own units, so it turns with the page. pdf.js runs with `useWasm: false`:
  the script versions of the JBIG2 and JPEG 2000 decoders need no request and no `wasm-unsafe-eval`.
- Letters the standard fonts do not have (Bangla, Hindi, Arabic, Chinese…) are saved as a picture of the text: it looks right
  but cannot be selected or searched in the saved file.
- "Cover" paints a white box. The words under it stay in the file: it is not redaction.
- Not there: re-flowing paragraphs or keeping the file's own fonts when text is edited, filling form fields, password-locked files, standard-font and CJK character
  maps for PDFs that do not carry their fonts. Changing the page order or merging loses form fields and bookmarks.
  Closing the tab throws away what was not saved, without asking.
- Run on Linux only (open by path and by the file window, every tool, Save, saved file rendered). Not run on Windows or
  macOS.

## Safety check and default browser (Android)

- Settings > Safety check is drawn by `secSafety()` in `ui/pages.html`. Opening it asks for an update check and opens
  the password store, once per visit.
- Rust sends the page only two flags for each login, `weak` and `reused` (`logic/autofill.rs`), never the password.
  Weak means short, digits only and under 12, one repeated character, a very common word, or the same as the user name.
  Nothing is compared with lists of leaked passwords.
- Settings > Default browser uses `defaultMake` (the system's question) and `defaultSettings` (the phone's default apps
  screen, for when Android no longer asks).
- The pages and the Rust rules are tested on Linux. The two new parts of `Bridge.java` are first compiled by the build
  on GitHub, and nothing here has been run on a phone.

## The Android top bar is its own strip

The bar is not drawn into web pages. The app's second web view (`Panel.java`, the same `phone-bar.js`) is a 52dp strip at
the top, and the page's web view starts under it, so no site can put its search box behind the bar. The same view grows
over the whole screen for the menu, the tab list, the address editor and translation. `window.__RM_NATIVE_BAR` tells the
script which arrangement it is in. Sliding on the page (`Panel.watch`) puts the strip away and brings it back; Find in
page takes its place. Settings, Passwords and Addresses hide the strip (`on_page_load` in `logic.rs`), so Settings has
its own back arrow.

The start page on Android (`pageHome` in `pages.html`) has its own search box, so the bar above it has no address box.
Shortcut pictures are the site icons the app has seen (`logic/home.rs`, kept for sites in history or bookmarks, never from
private tabs, removed with the history).

The Java here was compiled against API 23 class files only (parts of the app that need newer classes could not be), and
the arrangement was tried in Chromium with a stand-in for the app, not on a phone.

## Accessibility on Android

`secAccessibility` in `pages.html`, `logic/access.rs`. *Default zoom* is the `page_zoom` setting that used to be *Text
size* under Appearance.

- A zoom chosen from the menu (*Show zoom option in main menu*) is kept for that site in `site_zoom`; one equal to the
  default is removed. A private tab keeps its choice in memory only.
- *Force enable zoom* rewrites the page's viewport tag (`freeZoom` in `addons.js`). It cannot reach frames or a page
  that blocks pinching in its own touch handlers.
- Pinch zoom needs `setBuiltInZoomControls(true)` on the page's web view.
- *Simplified view* looks once, 1.2 s after a page loads, for an article the reader can show, and offers it.

## Site controls on Android

The button in front of a web address, and **Site controls** in the menu, open a sheet (`sitePanel` in `phone-bar.js`,
`logic/site.rs`). Only the panel can ask for it or act on it, and the site is always the one of the tab in front.

- **Delete site data** ends the cookies the site can see (`Bridge.clearSite` names every domain and path each can have
  been set for) and the page then empties its own storage, databases, caches and service workers and reloads. Storage of
  frames from other sites is not touched.
- **Last visited** comes from the history, which keeps 500 entries and nothing from private tabs.
- **About this page** is a search for "about <site>" with your search engine; only the site's name is sent.
