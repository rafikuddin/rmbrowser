<p align="center"><img src="assets/rm-browser.png" alt="RM Browser shield logo" width="160"></p>

# RM Browser

*Open source. Private. Secure.*

A small multi-OS browser. The computer versions are written in Rust; the Android version is a small Java app (see "Android" below).
The computer versions use the operating system's own web engine
(WebView2 on Windows, WebKit on macOS, WebKitGTK on Linux) through [`wry`](https://crates.io/crates/wry),
with windows from [`tao`](https://crates.io/crates/tao).

**Status: not compiled yet.** The author had no way to download crates, so the code has only been
syntax-checked with `rustfmt` and the page scripts have been run against a mock. Expect a few
compile errors on the first `cargo build` (see "Unverified" below). Paste them back and they are quick to fix.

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
  Ctrl+Tab between the two most recent tabs, tab hover cards, a backup button on or off, and page zoom for every page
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
- **Unblock sites** (a card on the same page). Sends web pages through a proxy or VPN program you already have, to open
  sites your network blocks. It is **not a VPN service**: there are no servers behind it. It comes filled in for
  **Cloudflare WARP** (127.0.0.1, port 40000), which is the only ready-made choice; the type, address and port can still be
  changed. **Check** tells you whether anything answers there. When the browser starts (Android: when you switch it on) it
  looks at the proxy, and if nothing answers it **opens pages directly** and says so, instead of leaving you offline; a
  setting makes it stop loading pages instead. On Windows, macOS and Linux a change is used after a restart (there is a
  **Restart now** button and your tabs come back). On Android it is used at once. The menu says "Proxy on", or
  "Proxy down" when it fell back to direct.
- Settings: also HTTPS-only for typed addresses
- **Default browser, passwords and autofill**: a Default browser section (computers), a password manager that saves and fills
  logins from an encrypted file, and saved addresses (computers and the phone). See "Default browser, passwords and autofill" below.
- **Languages** (computers and the phone): Settings, Languages has Preferred languages, Spell check and Google Translate, like
  Chrome's. A "Translate page" item is in the main menu. See "Languages" below.
- **Backup to OneDrive** (Google Drive backup was removed)
  - Sign in with the account. No passphrase.
  - One backup file per device, kept in an app-only folder.
  - On a fresh install, sign in and choose which device's backup to restore.
  - What goes in: bookmarks, history, open tabs, settings (each can be switched off). Never passwords or addresses.

## Android

The phone app lives in `android/` (Java, Gradle, no Rust; see "Why the phone app is still Java" below). A first version written
in Rust is in `android-rust/` (see "Android in Rust" below); both are built, and they install side by side. It is a separate program from the computer ones, but it shows
the same pages: `ui/pages.html` is built into the app, so the new tab page, settings, history, bookmarks and downloads look and
work the same. The GitHub build makes `RM-Browser-android-test.apk` (or `RM-Browser-android.apk` if you set the signing key).

What it has: tabs (the number button), address bar (URL or search with the engine you chose), Home button, back and forward,
bookmarks, history, downloads (through Android's download manager), share, file upload, full-screen video, dark mode,
HTTPS-only for typed addresses, text size, the same Extensions add-ons (ad and tracker blocking at the network level),
**OneDrive backup and restore** (see "Backup on the phone" below), **self-updating** (see "Updating the phone app" below),
and opening web links from other apps (you can pick it as the default browser).

What it does not have yet: vertical tabs, tab search, finding text in a page, notifications from websites, and switches for
pop-ups and JavaScript (see "On the phone (Notifications and Site settings)" for why).

Install: open the `.apk` on the phone (from **Releases**) and allow installing from that source when Android asks.

**Settings on the phone** look like Chrome for Android's: a "Search settings" bar, then rounded rows under **Basics**
(Backup and Sync, Search engine, Autofill and passwords, Privacy and security, Extensions) and **Advanced** (Notifications, Appearance,
Site settings, Languages, Downloads, About RM Browser), each with one
line under the name (for example the search engine in use). Tapping a row opens that section under a back arrow; the phone's
own Back key does the same. The search bar matches names and keywords ("dark" finds Appearance and Extensions). There is no
"You and Google" account row, Address bar position, Safety check or Default browser row because the phone app does not have
those features (the menu has **Make RM Browser default** instead). This is the shared `ui/pages.html`; computers keep the sidebar layout.

**The menu on the phone** (the three dots) looks like Chrome for Android's: a rounded card at the top right with a row of four
round buttons (Back, Forward, Add or Remove bookmark, Reload, which turns into Stop while a page loads), then rows in
groups with a thin line between them:
- **Install update** (only when a downloaded update is waiting, in the accent colour), **New tab**, **New Incognito tab** and
  **Add tab to new group** (it reads **Add tab to group** once a group exists, and **Remove tab from group** when the tab
  is in one; it is left out in a private tab);
- **History**, **Bookmarks**, **Downloads**;
- the page rows, on a web page only: **Share…**, **Find in page**, **Translate…** (it reads **Show original** while the page is
  translated), **Listen to this page** (**Stop listening** while it reads), **Show Reading mode** (**Exit Reading mode**),
  **Add to Home screen** and **Desktop site** with a checkbox at the end of the row (see "The page rows" below);
- **Extensions** (with the number of ads and trackers blocked on the page) and, on a web page, **Pause add-ons on this site**
  or **Turn add-ons back on for this site**;
- **Delete browsing data** (opens Settings, Privacy and security, where history is cleared), **Settings**, **Help and About**;
- **Make RM Browser default**, only while RM Browser is not the default browser. It asks Android's own question
  (`RoleManager`, Android 10 and later) and falls back to the Default apps screen in Settings.
Back and Forward are greyed out when there is no page behind or ahead, and Bookmark is greyed out on the new tab
page and other built-in pages (the page rows are simply left out there). Chrome's Recent tabs, Customize and Download-page rows are left out
because RM Browser has none of those. A long menu scrolls on a small phone. The colours follow the app's Light and Dark theme.
`MenuModel.java` decides what is shown (and is tested on a computer), `MenuPopup.java` draws it.

**The page rows (Android).** What each one does, and what it cannot do:
- **Share…** opens Android's share sheet with the page's address (it used to be a round button).
- **Find in page** shows a find bar under the address bar: type to search (`WebView.findAllAsync`), up and down arrows step
  through the matches and the count shows `2/7` or `No matches`. The bar closes with its X, with the Back key, when you switch
  tab or when a new page starts loading.
- **Translate…** asks for one of 76 languages (the phone's own first) and translates the page *in place* with Google Translate,
  with the same page script as the computer versions (`ui/pagetr.js`). **The page's text is sent to Google**, and the list is
  headed "Translate with Google to…" so it is clear. The app asks the page for text a few times a second and puts the
  translation back, so a web page cannot call the app (`PageTranslator.java`, `PageTranslate.java`). It translates up to 600,000
  characters per page; if Google fails, the page is put back and the reason is shown. **Show original** puts the text back. A
  new page, closing the tab, or leaving the page ends it. Text that appears later on the page is translated while the app is on
  screen. There is no automatic offer to translate, and no "always translate this language" list on the phone, and it works in
  private tabs too.
- **Listen to this page** reads the page's main text aloud with Android's text-to-speech (`TextToSpeech`), in the page's language
  when the phone has a voice for it, otherwise in the phone's language, and says so. It stops when you press **Stop listening**,
  switch tab, close the tab, start a new page or leave the app. It needs a voice installed on the phone. The article is found
  by `ui/reader.js` (the longest run of paragraphs; menus, side bars and footers are left out).
- **Show Reading mode** puts a clean copy of the article over the page: large readable text, the page's title and site on top,
  headings, lists, quotes, code and larger pictures. The page's own script cannot reach it (it lives in a closed shadow root)
  and nothing from the page is written back as HTML, only text. It follows the app's light or dark theme. The Back key leaves
  it first. A page without a recognisable article says "Reading mode is not available for this page".
- **Add to Home screen** asks the phone's launcher (`ShortcutManager.requestPinShortcut`) to put the page on the home screen. The
  picture is a round letter on a colour chosen from the site (a favicon is not fetched). It is left out when the launcher
  cannot take shortcuts, and in private tabs. **Some phones (Xiaomi included) refuse in silence until "Home screen shortcuts"
  is allowed for RM Browser in the phone's app settings**, so the app says where to look. Chrome calls this row "Install and
  create shortcut"; RM Browser has no installable web apps, so it is named for what it does.
- **Desktop site** (checkbox) makes sites see a Linux computer instead of an Android phone (the phone's user agent with `Linux;
  Android ...` replaced and `Mobile` removed) and asks for a 1024-pixel-wide window, then reloads. It is kept per tab while the
  app runs and is not saved.

**Private (Incognito) tabs on the phone.** **New Incognito tab** in the menu, or the **Private** button in the tab switcher, opens a tab
that works like this:
- It gets its own web view *profile* (`androidx.webkit` multi-profile: `WebViewCompat.setProfile`), so its cookies, site
  storage and cache are apart from every other tab's. All private tabs share one profile for the session, so a site you sign
  in to in one private tab is signed in in the others, and nothing carries over from your normal tabs.
- It is never added to history, never saved in the session (so it is gone when you restart the app or Android closes it in
  the background), and left out of OneDrive backups. Downloads still go to the Downloads folder but are not added to the
  Downloads page. Bookmarks you add are kept.
- Android's autofill is switched off for it, and on Android 13 and later it shows no picture in the list of recent apps.
  Screenshots are **not** blocked.
- While a private tab is in front the whole app is dark with a lavender accent, and the address box has the Incognito icon.
  The start page of a private tab (`about:private`, built into `ui/pages.html`) says what is and is not kept.
- It needs an Android System WebView that supports multi-profile. If it does not, the phone says "Private tabs need a newer
  Android System WebView" and no private tab is made. A private tab never falls back to the shared profile: if its own
  storage cannot be set up, the tab is closed.
- When the last private tab is closed its cookies and site data are cleared. Android will not delete a profile that was
  used in the running app, so each private session has a new profile name (`rm_private_<time>`) and the old ones are deleted
  the next time the app starts, before any web view exists (`PrivateProfile.purgeOld`).
- Private tabs cannot be put in a group.

**Tab groups on the phone.** **Add tab to new group** asks for a name and one of nine colours (Grey, Blue, Red, Yellow, Green,
Pink, Purple, Cyan, Orange; the first colour no group uses is suggested). The tab switcher shows a group as a coloured heading
with the group's name and number of tabs, and a coloured dot on each of its cards. Touch the heading to hide or show its
tabs (this is not saved); its ⋮ has **Rename or change colour**, **Ungroup tabs** and **Close group**. A tab can be added to
an existing group from the menu (**Add tab to group**) and taken out again (**Remove tab from group**). The tabs of a group
always sit next to each other, and a group with no tab left is dropped. Groups, their names and colours are saved with the
session (`restore_groups` and `restore_tab_groups` in `state.json`; the computer versions ignore these keys).
`TabGroups.java` holds the rules and is tested on a computer.

**Tab switcher on the phone (Chrome style).** Touching the tab count opens a full-screen grid instead of a list:
- Two columns of cards. Each card has the site's first letter in a circle (the Incognito icon for a private tab), the page title,
  a close **X**, and below that a rounded picture of the page. The tab in front has a tinted card (the accent colour mixed into
  the card colour). Touch a card to open it.
- Top row: a round **+** (new tab, or new private tab while the Private pane shows), a pill with **Tabs** (the number of tabs in
  a square, `99+` above 99) and **Private** (the Incognito icon), and a ⋮ menu. The menu is a rounded card at the top right
  with rows only, like Chrome's: **New tab**, **New Incognito tab**, **New tab group**, **Close all tabs**, **Select tabs**,
  **Delete browsing data** (opens Settings at Privacy) and **Settings**. On the Private pane there is no New tab group (private
  tabs are never grouped) and the close row says **Close all private tabs**; with no tabs there is no Close all or Select tabs.
  Closing all asks first (and for private tabs says their sign-ins and history are forgotten).
- **New tab group** opens a new tab and asks for the group's name and colour; the grid stays up so you see the new group.
- **Select tabs** puts a tick box on every card in place of the close button and replaces the top row with a bar showing a back
  arrow, **N selected** (or "Select tabs" when none) and a ⋮ menu. A tap on a card ticks or unticks it; the search bar and group
  options are hidden meanwhile. The bar's menu has **Select all** (or **Clear selection** when all are ticked), **Close tabs**
  and **Add to tab group** (normal tabs only; it asks for an existing group or makes a new one). Closing ticked tabs does not
  ask first. Back leaves select mode, and a second Back closes the grid.
- **Search your tabs** filters the cards: every word you type must be in the page title or the site address. While a search is on,
  the cards show as one flat list without group headings.
- The Private pane is lavender and shows only private tabs; the Tabs pane shows the rest. When you close the last private tab
  from the Private pane the grid returns to the Tabs pane. While the grid shows the status and gesture bars take its colour, and
  on Android 13 and later the list of recent apps shows no picture while the Private pane is up.
- The pictures are taken from the live page when you leave a tab and when the grid opens (`View.draw` into a 360-pixel-wide
  bitmap). They are kept **in memory only** (never written to the phone, never backed up), they are dropped when the tab is
  closed, and a tab that has none (not opened yet since the app started, or the capture came out blank) shows its big letter.
- Back closes the grid. Turning the phone redraws it with the new card width.
`TabSwitcher.java` holds the rules (which tabs show for a pane and a search, headings, collapsing, the card size, the labels) and
is tested on a computer. `TabGrid.java` draws the grid and `Thumbs.java` takes the picture.

**Why the phone app is still Java, not Rust.** The computer versions use wry (the Rust web view library). On Android wry
supports one web view only: its Android `build_as_child` is the same as a normal web view and `set_bounds` does nothing, so
the layout the computer versions use (a toolbar web view plus one web view per tab) cannot be built there. wry also always
needs a small generated Kotlin layer (`WryActivity` and a `WebViewClient`) and `cargo-ndk` in the build. A Rust phone app would
therefore be a different program: one web view, tabs kept as a list of addresses, the toolbar drawn on top of pages. A first
version of that is now in `android-rust/` (see "Android in Rust" below). It has far fewer features, so the Java app stays
until the Rust one does everything it does.
**Updating:** the app can update itself (see "Updating the phone app" below), but only when builds are signed with your own key.
A build made without your own key is signed with a throw-away key, so a newer build cannot be installed over it.
Remove the old app first. That deletes its bookmarks and history, so press **Back up now** in Settings, Backup and Sync
first and restore after the new app is installed (the sign-in key for the backup is deleted with the app, so you sign in
again). To make updates install over each other, make a key once and add four repository secrets
(Settings, Secrets and variables, Actions): `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`ANDROID_KEY_PASSWORD`. Never put the key file in the repo (`.gitignore` already skips `*.jks`).
Keep the key and its passwords safe: if you lose them you cannot ship an update over the installed app.

To build it yourself: install Android Studio (or JDK 17 plus the Android SDK, platform 35), open the `android/` folder,
and run **Build, Build APK(s)**, or `./gradlew assembleRelease` inside `android/`.

| Folder | What is in it |
| --- | --- |
| `android/app/src/main/java/app/rmbrowser/MainActivity.java` | the window: tabs, address bar, menu, downloads, messages from the pages |
| `.../Store.java` | the saved data (`state.json`, same shape as the computer version) |
| `.../Pages.java` | address rules, and serving the built-in pages from `https://app.localhost` |
| `.../MenuModel.java`, `MenuPopup.java` | the three-dot menu: which buttons and rows show for the page in front, and the card that draws them |
| `.../PageTools.java` | the rules behind the page rows: desktop user agent, find count, shortcut name and colour, cutting text for the voice, language list |
| `.../PageTranslator.java`, `PageTranslate.java`, `HttpFetcher.java`, `MiniJson.java` | translating a page in place: the per-tab engine, Google's requests and answers, the network call, and a small JSON reader |
| `.../Autofill.java`, `Vault.java`, `VaultData.java`, `KeystoreAead.java`, `PasswordRules.java` | passwords and addresses on the phone: the commands of the pages, what a web page may ask, the encrypted file, its key in the Android Keystore, and the rules shared with the computer version |
| `.../WebScript.java`, `BottomBars.java` | the script run at the start of every page (it lends `autofill.js` and `lang.js` the web view's `rmweb` channel), and the suggestion strip and translate offer drawn above the keyboard |
| `.../Languages.java` | preferred languages, Google Translate lists and the "offer to translate" decision (the same rules as `src/translate.rs`) |
| `.../Suggest.java`, `SuggestSource.java`, `SuggestFetcher.java`, `SuggestBar.java` | the list under the address bar: what matches and what is completed, the search engine's own suggestions, the real network call, and the view |
| `.../Notifier.java` | the "Update ready" notification, its category, and the Notifications row's permission question (Android 13 and later) |
| `.../SitePerms.java`, `SiteAccess.java` | Site settings: the rules (a site's own choice, the default, camera and microphone together, https only) and the question "Allow this site?" with Android's own permission step |
| `.../TabGroups.java` | tab group rules: colours, name cleaning, and where a tab goes so a group stays in one piece |
| `.../TabSwitcher.java`, `TabGrid.java`, `Thumbs.java` | the Chrome-style tab switcher: the rules (what shows for a pane and a search, headings, card size, labels), the grid that draws it, and the page pictures |
| `.../PrivateProfile.java` | the web view profile for private tabs: attach, cookies for downloads, end of session, clean-up at start |
| `.../Updater.java`, `AppUpdate.java` | looks for a newer build on GitHub, downloads it and checks its SHA-256; the steps and the page's status |
| `.../Installer.java`, `UpdateResult.java` | the Android side of updating: the signing-key check, the install session and Android's answer |
| `.../OneDrive.java` | OneDrive sign-in (loopback, PKCE), token refresh, the Graph calls (list, upload, download, delete) |
| `.../Backup.java` | what goes into a backup, the page's backup commands, and applying a restore |
| `.../KeystoreTokens.java` | keeps the OneDrive sign-in token encrypted with an Android Keystore key |
| `.../Blocker.java` | the block list (`ui/blocklist.txt`) and the rule that decides what to block |
| `.../ProxyTool.java` | Unblock sites: address checks, the proxy rules for the web view, and the Check button |

The pages talk to the app through `window.ipc.postMessage`, which exists only on `https://app.localhost` (Android
`WebMessageListener`), so no website can send the app commands. The built-in pages are sent with a strict content security policy.

## Android in Rust

`android-rust/` is the phone app written in Rust, as asked ("make the Android version in Rust"). You chose **one web view** and
to **replace the Java app**. It does not replace it yet: the first version cannot do much of what the Java app does, so the
Java app is still built, and this one installs next to it (`app.rmbrowser.rust`, called "RM Browser (Rust)"). Once the Rust
version has what you need, say so and the Java job and the `android/` folder can be removed.

**How it is built**

```
android-rust/rust/src/rules.rs   addresses, search, and the list of tabs (standard library only, tested on its own)
android-rust/rust/src/logic.rs   what happens for each message of a page or of the bar (no Android in it; tested)
android-rust/rust/src/app.rs     the window, the web view, the event loop and the connection to wry (Android only)
android-rust/ui/phone-bar.js     the address bar, tab list and menu, drawn into every page
android-rust/app/                the Gradle project: manifest, theme, MainActivity.kt, icons
android-rust/smoke.sh            starts the app on an emulator in the GitHub build and reads its log
src/state.rs, proxy.rs, translate.rs   the desktop files, used as they are (saved data, languages)
ui/pages.html                    the same new tab, settings, history and bookmarks pages as the other versions
```

wry shows **one** web view on Android. So there are no separate views for the toolbar and the tabs. Instead the bar is a small
script (`phone-bar.js`) that wry puts into every page; it draws the bar at the top in a shadow tree and moves the page down
52 px. A tab is an entry in a list in Rust (address, title); changing tab loads that address in the one web view. The Rust
program is a library (`librm_phone.so`) built by `cargo-ndk`; wry writes a few Kotlin files while it is built
(`WryActivity` and others, into `android-rust/app/src/main/kotlin/generated`, not kept in the repo) and `MainActivity.kt`
only sets the folder where Rust saves its files.

**What it has:** the address bar (typed address or search with your engine, HTTPS-only for typed addresses), the list of recent
searches and site matches under the box, the tab list (new tab, switch, close, close all), bookmarks (add, remove, the
Bookmarks page), history (written when a page has loaded, the History page, clear), the new tab page, the Settings page with
Search engine, Appearance and Languages, and a menu (new tab, bookmark, share, bookmarks, history, downloads, settings, help).
The same saved-data file shape as the computer version. **Add-ons (new):** the ad blocker, tracker blocker, pop-up blocker,
*Hide cookie pop-ups*, *Dark pages*, the list of sites where add-ons are paused, and *Text size* (Page zoom), see below.

**What it does not have yet** (the pages say "That is not in the Rust version of RM Browser yet." when you press such a button,
and the switches for these show as off):
- private tabs and tab groups; the page is loaded again when you switch tabs, so form text is lost (the scroll position is
  remembered and put back once the page has loaded, retrying for about three seconds or until you touch the page); tab
  pictures in the tab list. Private tabs and a switch without a reload cannot be done with one web view at all;
- Unblock sites (it needs Android's proxy setting, which wry does not reach), the third-party cookie switch;
- saved passwords, autofill, translating pages; downloads; website permissions and notifications; opening web links from other
  apps (default browser); OneDrive backup and restore; self-updating; address suggestions from the search engine (it has recent
  searches and your own history and bookmarks only); links that open a new window; text size and find in page.

**The add-ons in the Rust app.** It uses the same `ui/addons.js` and `ui/blocklist.txt` as the computer version, in a "live" mode
(`live:true` in the settings it starts with). A web view of wry takes its start-up scripts once, so they cannot be changed after
the view is made. So the script is started with the switches as they were when the app started, installs all of its parts, reads
each switch every time it is used, and the app sends the current switches (`window.__rmCfg({...})`, from `addon_cfg()` in
`logic.rs`) each time a web page starts and finishes. A switch you change in Settings therefore applies to the next page you
open; a page already open keeps what it had. What this cannot do, as on the computer: a tag written in the page's HTML may
already have started its request before the script removes it (the test `addons-test.js` prints this limit), so it blocks less
than the Java app, which can look at every request. *Text size* is the CSS `zoom` of the `<body>`, not Android's text size: it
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

### Updating the phone app (Android)

Settings, About RM Browser has the update card and a switch, **Update automatically** (on by default), like the computer
versions. The app reads `update.json` from the **latest** release on GitHub (the same file the computer versions read; the
build now lists the phone file in it, so **`build.yml` has to be replaced with this version**) and compares the build number
with its own.

- **Automatic** means: when you open the app and it has been about 6 hours since the last look, it checks. A newer build is
  downloaded by itself when the connection is **not metered** (Wi-Fi); on mobile data it only says a version is available and
  you press **Download**. The download is checked against the SHA-256 in `update.json` and thrown away if it differs.
- **Android always asks.** An app cannot install itself silently, so a downloaded update waits for you: press **Install** on
  the About page (or **Install update** in the ⋮ menu, which appears when one is ready), allow "Install apps" for RM Browser
  the first time (Android opens that screen), then confirm in Android's own dialog. RM Browser closes while it updates;
  open it again. Your bookmarks, history and settings stay.
- **It only works with your own signing key.** Android installs an update only if it is signed with the same key as the
  installed app. Without the four `ANDROID_*` secrets, GitHub signs each build with a new throw-away key, so the app cannot
  be updated and says so (the file is listed as `test_key` and not downloaded). Add the secrets once, install the first build
  made with them by hand (removing the old app first; back up to OneDrive before that), and every later build updates itself.
- Before offering **Install**, the app compares the downloaded file's signing certificate with its own and refuses a file
  that is not RM Browser, not newer, or signed with another key, with the reason on the About page.
- The file is given to Android's installer in a session, so Android never has to open a file of ours (this avoids the
  "problem parsing the package, EACCES" error that opening an APK from inside another app can cause).
- Needs two permissions in the manifest: `REQUEST_INSTALL_PACKAGES` and `ACCESS_NETWORK_STATE` (to see whether the connection is
  metered); `POST_NOTIFICATIONS` lets it say "Update ready" when the app is not on screen (see "On the phone (Notifications and Site settings)"). The repository to ask is the one that built the app (`RM_UPDATE_REPO`, put in the manifest by Gradle); a build
  made by hand has none and says "Updates are off in this build." A private repository cannot be read by the app.

### Backup on the phone (Android)

The phone app uses the same OneDrive app folder, the same file names and the same JSON as the computer versions, so a
backup made on a computer can be restored on the phone and the other way round. It needs **no new redirect address** in the
app registration: the sign-in uses `http://localhost` with a free port, the same as the computer, which Microsoft accepts for
the "Mobile and desktop applications" platform listed above. Nothing has to be typed in.

- **Connect** opens Microsoft's sign-in page in the phone's web browser (`ACTION_VIEW`). If RM Browser is the default
  browser, the app picks another browser, because the sign-in does not work inside RM Browser. While you sign in, the app
  waits for the answer on `127.0.0.1` for a few minutes. When Microsoft redirects back, the page says **Open RM Browser**
  (`rmbrowser://done`); that link only brings the app to the front, and it is also fine to switch back by hand.
- The sign-in token is kept in a file in the app's private folder, **encrypted with a key in the Android Keystore**. If
  that cannot be done the token is not kept at all (you sign in again next time); it is never written as plain text.
  Uninstalling the app deletes it.
- **Back up now**, **Restore a backup…** (any device's backup in the folder) and **Delete this device's backup** work as on
  the computer. A backup holds what the switches say: bookmarks, history, open tabs and settings.
- **Restore** adds bookmarks and history by address, replaces the settings the phone has (search engine, theme, text size,
  home page, the add-on switches and the paused-site list; computer-only settings such as the download folder and the proxy
  are ignored), and opens up to 10 of the saved tabs. Only web addresses are accepted, never the app's own pages.
- Passwords and addresses stay on the phone, encrypted, and are never part of a backup.
- Backup frequency and "Wi-Fi only" are saved, but nothing schedules backups yet, as on the computer.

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
src/launch.rs    reads a web link given on the command line (standard library only)
src/files.rs     the Downloads page's file checks and Open containing folder (standard library only)
src/update.rs    looks for a newer build on GitHub, downloads and checks it, starts the install
src/cloud.rs     upload, list, download, delete backups (OneDrive)
ui/chrome.html   tab strip (or tab list on the side), address bar, bookmarks bar
ui/tabsearch.html  the "search tabs" list
ui/menu.html     the menu popup
ui/pages.html    new tab, settings (including Extensions), history, bookmarks, downloads, help, welcome
ui/addons.js     the add-ons: runs at the start of every web page
android-rust/    the phone app in Rust (see "Android in Rust")
src/proxy.rs     Unblock sites: address checks, the Check button, restarting (standard library only)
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

Settings has two new sections, laid out like Chrome's: **Default browser** (computers only; on the phone the menu has "Make
RM Browser default") and **Autofill and passwords** (computers and the phone; see "On the phone" at the end of this section).

### Default browser

- **Make default** takes you to where the system keeps that choice, because no program can set it silently:
  - **Windows:** opens Settings, Default apps. Choose RM Browser, then press Set default. The page asks Windows again when you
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
  swaps the file in whole. **Nothing is sent anywhere. Passwords and addresses are never part of a cloud backup.**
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
  sites, filling into iframes (only the top page), and the Android app.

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
  and Linux the origin is `app://localhost`, which a web page cannot open. The Android Java app already checked this exactly.

### On the phone (Autofill and passwords)

Settings, **Autofill and passwords** has the same pages as on the computer (`ui/pages.html`): Passwords (`about:passwords`),
Addresses (`about:addresses`) and the three switches (Offer to save passwords, Suggest saved passwords, Suggest saved addresses).
The Java side is `Autofill.java`; the rules are the same as in `src/passwords.rs` (`PasswordRules.java` was compared with it on
553 inputs, 14,168 lines of output, and the two agree byte for byte).
- **The file** is `vault.bin` in the app's private folder: `RMA1` + a 12-byte nonce + AES-256-GCM data. The key is made in the
  **Android Keystore** (`KeystoreAead.java`, alias `rm-browser-vault`) and never leaves it. It is not in a backup (the app sets
  `allowBackup="false"` and backups never include it). If the phone is restored or the key is lost, the file cannot be opened:
  the page says so and offers **Reset** (which deletes the file only). A key that is there is never replaced while a file exists.
- **The channel.** `WebScript.java` is registered with `addDocumentStartJavaScript` for every page and talks to the app through a
  `rmweb` object made with `addWebMessageListener`. It runs in the top page only, never on the browser's own pages
  (`app.localhost`) and gives `autofill.js` a borrowed `window.ipc` for the moment it starts, then takes it back, so the page never sees
  one. The app uses a message only from the main frame **and** only when its origin is the address the tab shows. A page cannot
  replace `__rmFillLogin` / `__rmFillAddr`, and a page that replaces `window.ipc` or `window.rmweb` after the start gets nothing.
- **What you see.** Tapping a sign-in or address field shows the saved logins or addresses of that site in a strip above the
  keyboard (never the passwords); tapping one fills the page. After a sign-in that leaves the page without a password field, a
  "Save password?" box asks (Save or Update, Never, Not now). Nothing is asked in a private tab, for a site on the Never list or
  when the switch is off. A login waits 40 seconds for the next page, and a tab in the background is never interrupted.
- **Not included:** no screen-lock question before **Show** or **Copy** on the Passwords page, no import or export, no passkeys,
  no payment cards. A failed sign-in followed within 40 seconds by a page of the same site that has no password field (the
  same tab) is offered as a login to save; the computer version does the same.

## Languages

Settings, Languages (computers and the phone; the phone's own language settings still decide what Android sends with each
request; see "On the phone" at the end of this section).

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

### On the phone (Languages)

Settings, **Languages** has the same three groups as on the computer: Preferred languages, Spell check and Google Translate.
- *Preferred languages* are given to every page as `navigator.language` and `navigator.languages` (by `lang.js`, through
  `WebScript.java`), once the list is not the default one. A web view cannot change the **Accept-Language** header per app, so
  sites that read the header still get the phone's own languages, and the page says so. There is no restart.
- *Spell check* is the keyboard's and the phone's: the switch only marks fields "do not spell check" in pages opened afterwards.
- *Google Translate:* with the switch on, a page whose language is not in your list gets a **Translate this page?** bar above the
  keyboard area (Translate, a three-dot menu with "Translate to another language…", "Always translate <language>" and "Never
  translate <language>", and a close button). "Always" translates by itself, not in private tabs. The translating is the
  menu's **Translate…** (`PageTranslator.java`). The lists are the ones on the Languages page.

### On the computer (address bar suggestions)

Windows, macOS and Linux have the same list as the phone app, with the same rules (`src/suggest.rs` is a port of `Suggest.java` and
`SuggestSource.java`; the tests were ported too). The list is not part of the toolbar, which is only a bar high: it is a small web view of its own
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
- **Empty box.** Clicking the address bar on the new tab page (or emptying the box) lists your recent searches, read from the history like on the phone.
- **What is sent, and when.** Same as the phone: only to the engine chosen in Settings, Search engine (Google `suggestqueries.google.com`, DuckDuckGo `ac.duckduckgo.com`,
  Bing `api.bing.com`, Ecosia `ac.ecosia.org`), 150 ms after the last key, over https only, no cookies, no redirects, 3 seconds at most, at most 64 KB, and an answer for older text
  is thrown away. **Nothing is sent** from a private tab, for anything that looks like a web address, for `about:`, `javascript:`, `file:` and similar text, for text
  with `@`, for text over 100 characters or with 12 or more digits. The sites from your bookmarks and history are listed whatever the switch says and never leave the computer.
  **Settings, Search engine, Address bar, Show search suggestions** (on by default, as in Chrome) turns the engine's part off. The request does not go through the
  Unblock sites proxy: if your network blocks the engine, there are simply no engine suggestions.
- Tested here: the rules (`suggest-test.rs`, 205 checks: all of the phone's `SuggestTest` and `SuggestSourceTest` cases plus the JSON reader), the list code of
  `browser.rs` compiled and run against stand-ins for wry, tao and serde_json (`omni-harness/run.sh`, 80 checks: typing, completion, arrows, Enter, Esc, clicks, other boxes open, late answers,
  private tabs, switch off, nothing sent for addresses), the toolbar's address field and the list page in Chromium (`omnibox-test.js`), and the Settings page (`pages-test.js`).

### On the phone (address bar suggestions)

Typing in the address bar shows a list under it, like Chrome's (`SuggestBar.java`; the list covers the page while the box has the
keyboard). Tapping the bar lists your recent searches (see below); the address stays selected, so copying it works as before.

- **New tab page: the search box is a door.** On the phone the big search box on the new tab page (and the Incognito page) is read-only. Tapping it
  (the box, its magnifier or its rounded ends) tells the app `focusBar`; the app puts the cursor in the address bar at the top, opens the keyboard and lists
  your **recent searches** under it, as in Chrome (`MainActivity.focusAddressBar`, `pages.html`). On the computer versions the box stays a normal
  box.
- **Recent searches** (`Suggest.recentSearches`) are read from your history: the result pages of Google (any country, such as `google.com.bd`),
  Bing, DuckDuckGo and Ecosia, newest first, the same words only once (capitals ignored), at most eight, a clock icon and an arrow at the end
  of each row. Tapping a row searches for it with the engine chosen in Settings; the arrow puts the words in the box. The list is shown when the box
  is tapped or emptied, and is replaced by the matches as soon as you type. **Private tabs list nothing** (they keep no history, so they have no
  searches to list). Nothing is stored for this and nothing is sent anywhere. If you clear your history, the list is empty.

- **Completion.** "jugan" becomes "jugantor.com" with "tor.com" selected, so the next key replaces it, Backspace removes it, and Go opens it.
  The site is the one visited most (a bookmarked site first). Once a slash is typed, the addresses of that site's pages are used. Nothing is
  completed after Backspace, in the middle of the text, or for words with a space (`Suggest.inline`).
- **Rows, in this order:** the address you typed or the completed site (with its title), up to three matching pages from your bookmarks and history
  (a match at the start of the address, then the start of the title, then a word in the title or address), **the line that searches for what you typed**,
  and up to four suggestions from your search engine. A site row shows the page title and its address; the arrow at the end of a row copies
  its text into the box. Tapping a suggested search always searches (so "node.js" is a search, not the site node.js).
- **What is sent, and when.** The engine's suggestions need what you type to go to the engine: Google
  (`suggestqueries.google.com`), DuckDuckGo (`ac.duckduckgo.com`), Bing (`api.bing.com`) or Ecosia (`ac.ecosia.org`), the engine chosen in
  Settings, Search engine. It is asked 200 ms after the last key, over https only, without cookies and without following redirects, and a late answer is thrown away
  (`SuggestSource.java`, `SuggestFetcher.java`). **Nothing is sent** from a private tab, for anything that looks like a web address (a dot and no space, a
  `/`, a scheme), for `about:`, `javascript:`, `file:` and similar text, for text with `@`, for text over 100 characters, or for text with 12 or more digits.
  Matches from your bookmarks and history are shown whatever the switch says and never leave the phone.
- **Settings, Search engine, Address bar, Show search suggestions** (on by default, as in Chrome) turns the engine's part off. It is not
  in the OneDrive backup of the phone app (on the computer the same switch is part of the settings that are backed up).
- Not done: favicons in the rows (a globe or a star is shown), Chrome's trending searches, and hiding the home, reload and tab buttons while the box is open.
- Tested on a computer: the rules, including which addresses count as searches (`SuggestTest`, 148 checks), the engines' addresses and answers, including broken and hostile answers
  (`SuggestSourceTest`, 59), the list and the waiting, late answers, the recent searches, private tabs and the switch against stand-ins for Android
  (`SuggestBarTest`, 97), the Settings switch in Chromium at 320 to 600 px (`android-pw-test.js`), the new tab page's door in Chromium on the phone and the
  computer layouts (`pages-test.js`), and deliberate breakages of those rules (`mutate7.py` 47 and `mutate8.py` 22 for the code, `mutate-newtab.py` 6 for the page; all
  caught except one that changes nothing: the `return` after the hand-over).

### On the phone (Notifications and Site settings)

Two new rows in Settings under **Advanced**, in the order Chrome for Android has them: **Notifications** (before Appearance) and
**Site settings** (after Appearance). Only what the phone app can really do is there; the rest is left out on purpose, and the
Site settings page says so at the bottom.

- **Notifications**: since Android 13 the switch "may this app show notifications" is a permission the app must ask for. The first
  version of this row only opened Android's page, and because the app had never asked, the page showed everything off and greyed
  out. Now the app declares `POST_NOTIFICATIONS`, makes a notification category ("App updates") and the row **asks Android's
  question first** (Android 13 and later, when not yet allowed) and then opens Android's own notification page
  (`ACTION_APP_NOTIFICATION_SETTINGS`; if a phone has no such page, the app's details page). If the answer is no, a message says
  so and the page opens anyway, where **Show notifications** can be switched on by hand. The one notification the app posts is
  **Update ready** (`Notifier.java`): when a new version has finished downloading while the app is not on screen. It takes you to the app, is
  taken away when the app is open, and is only shown when notifications are on. File downloads have their own notification,
  made by Android's download manager. The web view has no web Notification API, so there is no "Notifications" permission for
  websites and no list of sites.
- **Site settings** has these pages (they open under the same back arrow; the Back key goes up one level):
  - **Location**, **Camera**, **Microphone**: the default for all sites, **Ask first** or **Blocked** (a default never allows
    anything by itself), then the sites you have allowed and the sites you have blocked. Tapping a site opens its page.
  - **All sites**: every site with a saved choice (up to 500), **Add site** by address, and **Reset all sites**. A site's page shows its
    three choices (**Ask first**, **Allowed**, **Blocked**) and **Reset permissions** for that site.
  - **Third-party cookies**: **Allow third-party cookies**, **Block third-party cookies in Incognito** or **Block third-party
    cookies**. The default is **Block**, which is what the web view
    did before, so nothing changes until it is switched (`CookieManager.setAcceptThirdPartyCookies`, set for each web view and again when the
    choice changes).
  - **Desktop site**: new tabs, and tabs restored at start, begin in desktop mode. The menu's own Desktop site checkbox still works per tab.
  - **Phone permissions** opens Android's page for the app, where location, camera and microphone are switched for the whole app.
- **How a request from a page is answered** (`SiteAccess.java`, rules in `SitePerms.java`): it is refused at once when the tab is
  not the one in front, another question is already open, the page is not `https`, or the address has no usable host. Otherwise the
  site's own choice decides; with none, the default (**Blocked** refuses; **Ask first** shows **Allow this site?** with Allow, Block and
  **Remember my choice for this site**, ticked at first). Dismissing the question means no and keeps nothing. A private tab remembers
  nothing and shows no box. A request for camera and microphone together is refused if either is blocked. After a yes, Android's own
  permission is asked if the app lacks it (location: either fine or approximate is enough). Only camera and microphone are ever given to a page
  (protected media and MIDI are refused). A choice belongs to the page's address with `www.` removed (`shop.example.com`).
- Saved site choices are in `state.json` (`site_perms`) and are **not** in the OneDrive backup, like passwords. The manifest asks for
  location, camera, microphone and audio settings, all marked not required, so the app still installs on a phone without them.
- **Not offered, because the web view gives the app no way to do it:** notifications from websites, pop-ups and redirects, JavaScript,
  sound, ads, protected content, sensors, USB and the other device rows in Chrome's list. (A JavaScript switch would also lock the
  person out of RM Browser's own pages. Pop-up blocking is the Extensions add-on.)
- Tested on a computer: the rules (`SitePermsTest`, 96 checks) and the whole question flow against stand-ins for Android
  (`SiteAccessTest`, 110 checks: every refusal, remembered and not remembered answers, private tabs, dismissing, cancel by the
  page, camera and microphone together, Android's permission step and its refusal, the wording), 21 deliberate breakages of
  those rules (`mutate5.py`, all caught), and the pages in Chromium at 320 to 600 px in light and dark (`android-sites-test.js`, 115 checks).

## Downloads

Settings, Downloads looks like Chrome's:

- **Location** shows the folder files are saved in, with a **Change** button. Change opens the system's folder window. Choosing
  the system Downloads folder again stores "no choice", so it keeps following the system. *Use the system Downloads folder*
  appears while a folder of your own is set.
- **Ask where to save each file before downloading**: off by default. When it is on, every download first opens a Save As
  window, starting in the saved folder with the suggested file name. Closing that window cancels the download.
- **Show downloads when they're done**: on by default. When a download finishes, the Downloads page opens in a tab in the
  background (the page you are reading stays in front). If a Downloads tab is already open, it is just refreshed.
- **The Downloads page** (menu, Downloads, or `about:downloads`) is laid out like Edge's:
  - On the left: a search box and the file types (All files, PDFs, Documents, Apps, Images, Compressed files, Videos, Audio,
    Others, sorted by the file ending). On a phone-width window they become a row of chips above the list.
  - On the right: the files grouped by day (newest first), each on a card with its time and folder, **Open containing
    folder** (selects the file in Explorer on Windows and in Finder on macOS, opens the folder on Linux), **Delete file**
    (deletes it from the disk for good, there is no recycle bin step; the card stays, struck through and marked *Removed*),
    and an **X** that removes the card from the list only.
  - **Clear all** empties the list (the files stay in the folder). A download that is still running shows a progress bar;
    one that failed or was cut off by closing the browser says *Download failed*.
  - Entries saved by older builds have no folder, so they show without the file buttons.
  - The page never sends a file path: it names an entry (name, folder, time) and the browser looks the path up in its own
    list, refusing names that are not plain file names.
  - Android shows the same layout with search and file types, but no file buttons, X or Clear all (the phone's own downloads
    app does that).
- The folder is not part of a backup restore: a path from another computer means nothing on this one.
- File names from the web are cleaned first (no folders, no `<>:"/\|?*`, no trailing dots, no reserved Windows names).
- **Android:** downloads go through Android's download manager into the phone's Downloads folder, so the Android app keeps the
  short version (an *Open Downloads folder* button). The three new options are for computers.

How the windows are made (`src/dialogs.rs`, no extra crates): Windows runs a small PowerShell script (Windows Forms folder
and Save As dialogs, shown on top), macOS asks `osascript` (`choose folder`, `choose file name`), Linux uses `zenity` or, if
that is missing, `kdialog`. If none can be run, Change shows a message and "ask where to save" saves in the folder instead of
losing the download.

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
- **Android:** requests are answered with an empty "blocked" reply before they are sent (`shouldInterceptRequest`), which is
  stronger. The same script still runs for the page-level parts (ad boxes, cookie banners, pop-ups, dark pages, YouTube).
- **Pause on this site** keeps a list of sites (`addon_off_sites` in the saved data). A paused site also covers its
  subdomains. The list is cleaned when it is loaded, because it ends up inside a script.
- The count in the menu is the number of requests and tags that were stopped on the current page.

**What it cannot do (be honest about this):**

- On computers the blocker is a script, not a network filter. A script that is written straight into the page's HTML (for
  example `<script src="https://ads.example/x.js">`) can still start loading before the script can look at it. The
  element is removed, but the request may already have gone out, and a static script tag may still run. Ads that load
  later from JavaScript are stopped. Android does not have this gap. A full fix on Windows needs the WebView2
  resource-request hook, which `wry` does not offer yet.
- It is not as complete as a big list such as uBlock Origin's: the list is about 140 entries. Some ads and some anti-ad-block
  walls will get through.
- Skipping YouTube ads is best effort. YouTube changes its page often, so it may stop working until the script is updated.
- Dark pages is a colour trick (invert, then flip the hues back, with pictures and video turned the right way again).
  It is fine for text pages and looks odd on some sites. Turn it off for those with Pause, or switch the add-on off.

### Unblock sites (proxy)

This is the answer to "an add-on that works like a VPN". Be clear about what it is: **RM Browser cannot be a VPN by itself.**
A VPN needs servers in other places, they cost money to run, and nothing in a browser's code can replace them. What the
browser can do is send its pages through a proxy that something else provides. Where that something comes from:

- **Cloudflare WARP** (the default, address 127.0.0.1, port 40000). Nothing is listening there until you switch WARP's
  local proxy on, which is why the card warns that pages open directly. Cloudflare's guide for the desktop WARP app
  (<https://developers.cloudflare.com/warp-client/warp-modes/>) says to click the cog, then *Preferences*, *Advanced*,
  *Configure Proxy*, tick the box and choose a port (40000 is Cloudflare's usual one); a *Local proxy* choice then
  appears in WARP's settings. The guide covers the Windows, macOS and Linux apps. **I could not try these steps on a real
  computer**, the guide is a saved copy that may be out of date, and newer versions of the app may have moved the
  setting. (The same mode is also a Cloudflare One device-profile setting.)
- **The easier way, no proxy needed:** switch the WARP app on in its normal mode. Then the whole computer, RM Browser
  included, goes through WARP, and Unblock sites can stay off. On a phone the 1.1.1.1 app with WARP works the same way.
- **Turn on Cloudflare proxy** (computers only, shown when the WARP app is found): runs WARP's own command-line tool,
  `warp-cli`, with `mode proxy` (older versions: `set-mode proxy`) and then `connect`, and waits up to 8 seconds for the
  proxy to answer. It looks for the tool in the usual install folder (Windows: `C:\Program Files\Cloudflare\Cloudflare
  WARP\warp-cli.exe`). It changes WARP's mode, so WARP then stops covering the whole computer until you switch it back in
  the WARP app, and it does **not** accept WARP's terms for you: the WARP app has to have been opened and switched on once.
  If a command fails, the card shows the first line the tool printed. **This was only tested against fake tools**, never
  against a real WARP.
- The answer of **Check** and of that button now stays in the card (before, it was a message that disappeared). When the
  proxy did not answer at start-up, the card offers *Restart now* only after a check shows that it answers, because a
  restart with nothing listening just shows the same warning again.
- **Neither way works if the network blocks WARP itself**, and nothing in RM Browser can tell that in advance. Whether a
  Grameenphone block can be got round this way has not been tested.
- **Any other proxy** you type in, if it is SOCKS5 or HTTP **and needs no login**.
- **Not** free proxy lists from the internet: whoever runs a proxy sees which sites you open.

On a phone the same job is often done by running a VPN app, which covers every app including this one. This add-on is for a
proxy you want only RM Browser to use.

How it works:

- **Computers:** the address is passed to the web view when it is created (`with_proxy_config`: HTTP CONNECT or SOCKS5).
  Every web view of one run (the toolbar, the menu, every tab, private tabs too) is made with the same address, because
  on Windows they share one engine that refuses to start with different options. That is why a change needs a restart.
  *Restart now* quits and starts the program again after it has exited (PowerShell on Windows, `sh` elsewhere), and the
  tabs come back. **New window** passes the proxy of the running window on to the new one (`RM_PROXY`).
- **macOS** needs version 14 or newer, and the `mac-proxy` switch in `Cargo.toml` (it is set for macOS builds only).
- **Android:** `ProxyController.setProxyOverride` (androidx.webkit). It needs a web view that supports `PROXY_OVERRIDE`;
  if it does not, the card says so and the switch goes back to off. A SOCKS5 address is tried as `socks5://` first and as
  `socks://` if the web view refuses that.
- **A proxy that needs a user name and password does not work yet.** Neither the SOCKS5 setting of the web view nor this
  page can send one. *Check* says so when the proxy asks for a login.
- **If the proxy is not there.** By default the browser looks at the proxy when it starts (computers; waits up to 1.5
  seconds) or when you switch it on (Android). If nothing answers, or it is not a SOCKS5 proxy without a login, pages open
  **directly**, the card shows a warning, and the menu says "Proxy down". Start the proxy and restart (Android: press
  Save) to use it. The other choice, **Stop loading pages**, keeps the proxy on whatever happens, so pages fail with
  "proxy connection failed" until it is back; use it only if going direct would be unsafe for you. The proxy is looked at
  only at that moment: if it stops answering later in the same run, pages fail until the next restart.
  The browser's own pages (new tab, settings) are served from inside the program, so they should still open and let you
  turn it off (not yet tried in the real window).
- A backup restored from another computer does **not** switch the proxy on or off here.
- **What Check proves:** that something answers at that address, and for SOCKS5 that it speaks SOCKS5 without a login. It
  cannot prove that sites will open.
- It will not beat every block. A proxy hides *where you connect to* from your network. It does not hide what you do from
  the proxy's owner, and sites can still block known proxy addresses. If a site is blocked only by its name lookup (DNS), a
  secure DNS setting on the device may be enough (Private DNS on Android, DNS over HTTPS on Windows 11). RM Browser does
  not change DNS by itself.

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
- Android does not update itself. Install the new `.apk` from Releases (see "Android").
- The macOS swap and the Windows silent install have not been run on a real computer yet.

### iPhone

There is no iPhone version. An iPhone app needs its own Swift project, and an iPhone only installs apps signed with an
Apple developer account (or re-signed with a tool such as Sideloadly, which needs a computer). The build does not try.

## Known limits

- Not compiled or run yet (see below)
- The Rust phone app (`android-rust/`) is a first version: see "Android in Rust" for what it lacks
- Chrome options that are not here: font size and custom fonts, side panels, split view, tab groups, tab preview
  pictures and memory use on the hover card, and choosing a colour theme from a store
- Updates are one channel (the newest build), with no "stable" and "beta" choice and no way to go back to an older build
- No find-in-page, no share, no desktop-site switch
- Back and Forward buttons are always enabled
- Backup frequency and "Wi-Fi only" are saved but nothing schedules backups yet. Use **Back up now**
- The add-ons are built in. Chrome Web Store extensions cannot be installed (see "Add-ons")
- HTTPS-only upgrades only addresses typed in the address bar
- Passwords and addresses stay on the device (encrypted) and are never backed up. There is no import or export of passwords
- Phone Site settings: location, camera, microphone, third-party cookies and the desktop-site default only; no website
  notifications, pop-up, JavaScript or sound switches. Saved site choices are not backed up to OneDrive
- Languages: no display language for RM Browser's own menus, no Enhanced spell check, no spell-check language list and no
  custom dictionary, and on Android no control over the Accept-Language header. Translation is Google's page proxy
- There is no iPhone version, and the BSDs are not wired up
- The Android app can only update itself when builds are signed with your own key
- Restoring merges bookmarks and history by address and replaces settings

## Unverified

**Android in Rust (new):** this is the least tested part of the project. `rules.rs` (about 290 checks) and the page-side bar
(`phone-bar.js`, 101 checks in a desktop browser at phone width, including the secret and look-alike-page cases) ran here.
`logic.rs` (18 tests: who may send which message, tabs, history, bookmarks, settings, restart) ran here against stand-in
versions of serde_json, chrono, dirs and rand, and I broke its rules on purpose and the tests caught it. `app.rs` was only
type-checked against **stand-ins I wrote for tao and wry**, so it shows moves and borrows that do not work but **not**
whether the real wry 0.56 and tao 0.37 have the calls I used. **The Rust of this app was never compiled with the real
libraries and nothing was run on a phone or an emulator.** The first GitHub build is the first real compile, so expect it
to fail once or twice: open the red step of **Android (Rust)** and send the error text. What I am least sure of:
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

**Android tab switcher (new):** the rules (99 checks: which tabs show for the Tabs and Private panes, the search, group headings and
collapsing, the card size at different widths, the blank-picture test, the labels and the colour mixing; and 25 more checks on
which rows the two ⋮ menus have) ran on a computer's Java.
I changed the rules on purpose 30 ways and each change was caught. The whole app was compiled against stand-in Android classes,
which can hide a wrong name or a wrong behaviour, and the old tab-list dialog is gone, so the first real build is the first real
test. **The grid was never drawn: nothing was run on a phone, and I have not seen it.** Things to look at first:
- that the page pictures appear. They come from `View.draw` on the live web view; if Android's web view gives a blank picture
  there, every card shows its big letter instead (the app does not crash, but it does not look like Chrome);
- the cards' size and spacing (about 187 dp wide and 255 dp tall on a 411 dp wide phone), the rounded corners of the picture
  (`setClipToOutline`) and the tinted card of the tab in front;
- the **+** button's icon sitting in the middle of its square, and the Tabs / Private pill with the tab count;
- the grid above the keyboard when you tap **Search your tabs** (the window shrinks, `adjustResize`), and that the cards come back
  when you clear the text;
- the status and gesture bar colour switching with the Private pane, and the grid's Back key;
- the ⋮ card: its place at the top right over the ⋮ button, the row icons and spacing, and that tapping outside closes it;
- **Select tabs**: the tick boxes and tinted cards, the "N selected" bar, and Close tabs / Add to tab group on several tabs
  (including when the tab in front is one of them); **New tab group** and its name box above the grid;
- that **Close all** and the **X** on a card behave when the tab in front is the one closed, and that the grid leaves the
  Private pane when its last tab goes;
- on Android 13 and later, that the list of recent apps shows no picture while the Private pane is up.

**Android updating:** the check, download, checksum and the steps (automatic on Wi-Fi, waiting on mobile data, refusing a
test-key build, failures, install hand-off) were run on a computer's Java against a pretend GitHub (124 checks), the
`update.json` writer in `build.yml` was run on fake build files, and the About page was checked in a desktop browser. **Not**
tried on a phone:
- the install itself (`PackageInstaller` session, Android's confirm dialog, the result receiver, `REQUEST_INSTALL_PACKAGES`);
  some phones (Xiaomi, for example) add their own installer screens or ask for more;
- the signing-key comparison (`getPackageArchiveInfo` with `GET_SIGNING_CERTIFICATES`) and the metered-network check;
- whether the app is allowed to download while it is in the background, and whether GitHub's real redirect works the same as
  my pretend one;
- reading the repository name from the manifest (`UPDATE_REPO`) at run time.
If **Install** does nothing or Android shows an error, send me the exact words.

**Android private tabs and tab groups (new):** the group rules (where a tab lands so a group stays in one piece, names, ids,
colours) and which menu rows show were run on a computer's Java (60 checks for groups, 130 for the menu; I broke the rules on
purpose and the tests caught it), and the private start page was checked in a desktop browser at phone width in the light,
dark and system themes. All the Android code was compiled against stand-in Android classes, which can hide a wrong name, so
the first real build may show one. **Nothing was run on a phone.** Things to look at first:
- that a private tab really has its own cookies: sign in to a site in a normal tab, open the same site in a private tab (it must
  not be signed in), then close the private tab, open a new one and check nothing is left;
- that `WebViewCompat.setProfile` is accepted right after `new WebView(...)` (it must be the first thing done with it) and that
  the private tab's page loads, including the built-in start page and its search box;
- that old `rm_private_*` profiles are really deleted at the next start (`ProfileStore.deleteProfile`), and that a phone with an
  old WebView says "Private tabs need a newer Android System WebView" instead of failing;
- the whole-app dark lavender palette switching on and off as you move between a private and a normal tab, and the status and
  gesture bars following it;
- that a private tab's downloads work with the private cookies and do not appear on the Downloads page;
- the tab switcher's group headings and dots, hiding and showing a group, the ⋮ actions, the colour picker and the
  name box with the keyboard (these are plain Android dialogs and were never drawn);
- that the picture in the list of recent apps is hidden for a private tab on Android 13 and later;
- that Xiaomi's own recent-apps screen and "Close all" behave (a private session ends when the app is closed).

**Android menu:** which buttons and rows show, their names, the greyed-out states, and the order were run on a computer's
Java (109 checks before the private and group rows were added), and the card's code was compiled against stand-in Android classes. A rough drawing of it at the same sizes
was looked at in a desktop browser. The real card was **never drawn by Android**: nothing was run on a phone. Things to look
at first:
- where the card lands (top right, under the status bar, with the shadow not cut off) and whether it clears the camera cut-out
  or the rounded corners on your phone;
- that a tap on an empty part of the screen or the Back key closes it, and that the card closes when you turn the phone;
- that the four round buttons fit side by side on a narrow screen, and that a long page address in **Pause add-ons on ...**
  is shortened with dots instead of pushing the card wider;
- that the card scrolls when the phone's screen is too short for all rows (it is about 700 dp tall with every row shown);
- that the greyed-out buttons really do nothing when touched;
- **Make RM Browser default:** `RoleManager.createRequestRoleIntent` shows Android's question on your phone. On some phones
  (Xiaomi, for example) it may instead open the Default apps screen, or show nothing. The row is hidden once RM Browser is the
  default. Android does not let an app make itself the default without asking.


**Android page rows (Find, Translate, Listen, Reading mode, Add to Home screen, Desktop site):** 577 checks of the rules, 77
of the translating engine (a pretend page and a pretend Google, with the clock under the test's control) and 214 of what the menu
shows ran on a computer's Java, and the page scripts were run in a computer's Chromium with the real Java engine driving them
(translate, put back, a failing Google, a page that refuses the script, Reading mode in light, dark and under a strict content
policy, the text for the voice, the Desktop-site window). That caught one real bug (choosing **Show original** and then
Translate again at once left translating stuck), now fixed. It is **not** a phone. Never tried on a real phone:
- the find bar: that typing finds and highlights matches in the real web view, that the arrows move between them, and that the
  keyboard shows and hides properly (`findAllAsync` and the find listener were not run);
- **Listen to this page**: that `TextToSpeech` starts, that a voice exists for your language, that the pieces follow each other
  without gaps, and that it stops when you leave the app. Newer Android hides other apps' voices unless the manifest declares
  them (the `TTS_SERVICE` query is declared, but it was not tried);
- **Add to Home screen**: whether your launcher accepts the request, and on Xiaomi whether you must allow shortcuts first;
- **Desktop site**: that sites really send their desktop version. The 1024-pixel window is set by a small script after the page
  starts and again when it finishes, so a page may jump once; a few sites ignore both;
- **Translate** on a phone: speed and battery use with the app asking the page several times a second, very large pages, and
  pages that rebuild their text all the time;
- **Reading mode** on real news sites: the article finder was tried on test pages only, not on real sites;
- that the longer menu (about 18 rows) scrolls smoothly and the checkbox at the end of **Desktop site** lines up.

**Android OneDrive backup:** the sign-in, token refresh, upload, list, download, delete and the backup commands were run
on a computer's Java against a pretend Microsoft and Graph server (137 checks, including a redirect with the wrong state, a
cancel, a time-out, a failed upload that keeps the old file, a download link that must not receive the token, and a restore
with bad addresses and settings). That is **not** the real Microsoft and **not** a phone. Never tried on a real phone:
- the real Microsoft sign-in (it needs the app registration described above to stay as it is);
- whether Android keeps the app alive while you sign in in the browser. Some phones (Xiaomi, for example) stop background
  apps quickly. If the sign-in ends with "Sign-in timed out" or nothing happens when you come back, tell me which phone;
- whether the **Open RM Browser** link returns to the app by itself (some browsers need a tap) and whether it opens a second
  copy of the app (the manifest uses the existing task, but this was not tried);
- the Keystore encryption of the token (`KeystoreTokens`; the JVM has no Android Keystore);
- choosing a different browser when RM Browser is the default (`queryIntentActivities`).

**Android:** the Java was checked with a compiler against stand-in copies of the Android classes, and its address rules and
saved-data code were run in a test. The block list rules, the paused-site list and `about:extensions` were part of that test. It has not been built with the real Android build tools, installed or run on a phone.
The pages were tested at phone width in a desktop browser with the same security policy. Most likely to need a small fix on
the first build: a Gradle or Android Gradle Plugin setting (`android/app/build.gradle`), the `androidx.webkit` message
listener (`addWebMessageListener`), the add-on request blocking in `shouldInterceptRequest` (it runs on a background thread, and
whether a blocked reply for an iframe or image looks right on a real phone), the way the page's height and the keyboard are handled with the system bars, and the
download manager. If the red Android job shows an error, send the text.

**Computer versions:**

These are the calls most likely to need a small change when you first build, because their exact
shape depends on the `wry` / `tao` version:

- **Phone Settings list:** shown in a desktop browser at phone width only, never on a phone. It colours the page background with `body:has(...)`, which needs a recent Android System WebView (105 or newer); on an older one the page keeps its old background but still works. Whether the phone's Back key and the arrow both land on the list inside the real app is untried.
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
- Unblock sites (new), computers: that the free Cloudflare WARP app's *Configure Proxy* steps (see above) work as Cloudflare's guide says, and whether Cloudflare WARP works at all on your network, whether
  `with_proxy_config` takes effect for every web view on WebView2 (it is passed as a
  start-up option), whether the browser's own pages and the update check still work with a proxy on, that the start-up
  look and the fall back to direct work in the real window, that *Turn on Cloudflare proxy* finds `warp-cli` and that its
  commands (`mode proxy` or `set-mode proxy`, `connect`) do what is expected on a real WARP install (the Rust is tested only
  against fake scripts; the Windows window-hiding flag is not compiled here) (the look itself is tested on its own), that *Restart now*
  really restarts (PowerShell waits for this program to exit, then starts it; check it on a path with spaces), that **New
  window** opens with the same proxy, and that nothing is shown on screen while the helper runs. The Rust is
  not compiled; the checks of addresses, the Check button and the `RM_PROXY` text are tested on their own. The macOS build
  with `mac-proxy` has never been built
- Unblock sites, Android: that `ProxyController` accepts the rules (`socks5://` then `socks://`), that pages really go
  through it on a phone, that the fall back to direct shows its warning, and that the pages already open are reloaded when you switch to them. The Java compiled against
  stand-ins for the Android classes and its logic was tested there; it was never run on a phone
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
  came from `wry`'s documentation and were never compiled here); every web view is built through `with_proxy`, so all of them
  get the same options, which WebView2 requires. Never run: whether WebView2 accepts `--lang=` and `--accept-lang=` (if the
  Accept-Language header does not change after a restart, that is the first thing to look at; `navigator.languages` is set by
  a script either way); whether its spell checker works at all in text fields and honours `spellcheck="false"` set on focus;
  the main menu's height (650, was 610) on a small window; and the page-language guess on real pages.
- **Phone: Autofill and passwords and Languages** (new). **Never run on a phone and never built with the real Android
  toolchain**; the first proof that it compiles is the Android job on GitHub. If it stops with "cannot find symbol", look first at
  `WebViewCompat.addWebMessageListener`, `WebViewCompat.addDocumentStartJavaScript`, `ScriptHandler` and `WebViewFeature.DOCUMENT_START_SCRIPT`
  (androidx.webkit 1.12.1; they were checked against the documentation, not compiled), then at `KeystoreAead.java` and the views
  in `BottomBars.java`. What was tested on a computer: all the Java rules and classes against stand-ins for Android (242 checks
  for the vault, the commands of the pages, the web messages, languages and settings; the whole file format with a software
  key; wrong key, missing key, changed byte, foreign file, limits), 22 deliberate breakages of the security rules (all caught),
  the Java rules against the Rust ones, the settings pages at 320 to 600 px wide in light and dark, and **the real
  `autofill.js` and `lang.js` in Chromium driven by the real Java code** (47 checks: tapping a field fills the right login and
  only that site's, a page that replaces `ipc`, `rmweb` or the fill function gets nothing, a frame is ignored, the save offer
  after a sign-in, private tabs, the switches, addresses, `navigator.language`). **Never run:** that `window.rmweb` exists when the
  document-start script runs (if not, the script leaves quietly and autofill and the preferred languages are simply off: look
  for that first if a field shows no strip), the Android Keystore (key made on a phone with no screen lock, a phone restored
  from a backup, an OEM keystore that refuses `AES/GCM` 256), the strip's place above the keyboard on Xiaomi and other
  skins (it sits at the bottom of the page area, which the app keeps above the keyboard through the window's bottom inset with `adjustResize`; some skins report that inset late or not at all), the translate offer bar, and the answer of
  `onPostMessage` for pages in the background. There is no screen-lock question before Show or Copy on the Passwords page.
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
- **Phone: address bar suggestions** (new). **Never run on a phone and never built with the real Android toolchain.** What was never tried:
  that the completion works with Gboard (the app adds the rest of the name to the box and selects it from inside the text watcher; a
  keyboard that is composing a word may place the cursor or the next letter differently), that the list sits correctly under the bar
  and above the keyboard on this phone and in the dark and light themes, that Back and the tab button close it, that each of the four engines
  answers in the shape the code reads (`["text",["suggestion", ...]]`; read from their documentation and from other browsers' settings, never
  asked from here because the computer used for this work has no internet), and the look of the rows. If the build stops with
  "cannot find symbol", look at `Editable.append`, `EditText.setSelection(int, int)` and `TextView.getSelectionStart`.
- **Phone: the new tab search box and recent searches** (new). **Never run on a phone.** What was never tried: that a tap on the read-only box reaches the
  app and moves the cursor out of the web view (the web view may keep the focus, or take it back after the page's own touch handling; the app asks for
  the keyboard twice, at once and 150 ms later, for that reason), that the keyboard really opens on this phone (HyperOS) and the list is not covered by it,
  that the list is shown when the address bar is tapped directly (it needs the window to have focus and the phone to be in touch mode, so Android's own
  focus at start-up lists nothing), that Back closes the list, and that the history of a real Google search holds the address with `q=` in it (Google
  may rewrite its result address on this phone, then that search is not listed). If the build stops with "cannot find symbol", look at
  `View.hasWindowFocus` and `View.isInTouchMode`.
- **Phone: Notifications and Site settings** (new). **Never run on a phone and never built with the real Android toolchain.**
  The rules and the question flow were tested against stand-ins for Android (see "On the phone (Notifications and Site settings)").
  If the Android build stops with "cannot find symbol", look at `GeolocationPermissions.Callback`, `PermissionRequest`
  (`RESOURCE_VIDEO_CAPTURE`, `RESOURCE_AUDIO_CAPTURE`), `Settings.ACTION_APP_NOTIFICATION_SETTINGS` and `EXTRA_APP_PACKAGE`,
  `CookieManager.setAcceptThirdPartyCookies` and `Uri.fromParts`; the stand-ins had these added by hand from the documentation.
  **Never run:** that the web view calls `onGeolocationPermissionsShowPrompt` and `onPermissionRequest` for pages loaded from
  `https` addresses and that the question appears above the page; that Android's permission box then appears and its answer
  arrives in `onRequestPermissionsResult` (request code 72); that a phone with Xiaomi's own permission manager does not block
  the camera or location before the app can ask; whether `getUserMedia` really goes through after Allow; that the third-party
  cookie switch changes what a site can do (some sign-in pages are the first to show it); that the notification page opens
  on HyperOS; and the look of the new pages on a real screen.
  **Notifications row, second version** (after the first showed Android's page with everything off): never run. Whether Android's
  question appears on HyperOS when the row is tapped, whether **Show notifications** and the **App updates** category then
  appear and can be switched, whether Xiaomi's own "Notifications" permission screen overrides the answer, and whether "Update
  ready" shows (the app has to be off screen when a download finishes) and opens the app when tapped. The rules and the calls
  were tested against stand-ins for Android (`NotifierTest`, 42 checks, and 13 deliberate breakages in `mutate6.py`, all caught).
  If a build stops with "cannot find symbol", look at `NotificationChannel`, `Notification.Builder(Context, String)`,
  `NotificationManager.areNotificationsEnabled` and `Manifest.permission.POST_NOTIFICATIONS`.
- Layout with tabs on the side (the toolbar view covers the whole window and the page views sit on top of it) and the
  bookmarks bar that appears only on the new tab page (the page area is resized when the address changes)
- Ctrl+Tab: pages tell the browser about the key through a small script. A web view may keep Ctrl+Tab for itself on
  some systems, in which case the keyboard shortcut does nothing but the tab list and buttons still work
- The menu fix itself (a menu web view made on open, on top of the tab views) was worked out from how Windows and macOS stack
  child web views, not tested on a real window. If the menu still does not show, say which system and what happens

`Cargo.toml` pins `tao 0.37` and `wry 0.56`. If a method is missing, check its docs on docs.rs for that version.
