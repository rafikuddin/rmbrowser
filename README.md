<div align="center">

<img src="assets/rm-browser.png" alt="RM Browser shield logo" width="120">

# RM Browser

🇺🇸 [English](README.md) | 🇧🇩 [বাংলা](README.bn.md)

![Version](https://img.shields.io/badge/version-v0.1.0-2f7ec1?style=for-the-badge)<br>
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-7b1f7a?style=for-the-badge)<br>
![Rust](https://img.shields.io/badge/Rust-2021-d9b32c?style=for-the-badge&logo=rust&logoColor=white) [![License](https://img.shields.io/badge/license-Apache%202.0-73aa30?style=for-the-badge)](LICENSE)

[![Build](https://img.shields.io/github/actions/workflow/status/rafikuddin/rmbrowser/build.yml?label=build&logo=github)](https://github.com/rafikuddin/rmbrowser/actions)
![Downloads](https://img.shields.io/github/downloads/rafikuddin/rmbrowser/total?label=downloads)
![Stars](https://img.shields.io/github/stars/rafikuddin/rmbrowser?label=stars&logo=github)

A small, fast, open-source web browser for computers and phones, written in Rust.

<a href="https://rafikuddin.github.io/rmbrowser/"><img src="docs/banner.png" alt="RM Browser on a computer and on a phone" width="100%"></a>

</div>

## Download

| System | File |
| --- | --- |
| Windows 10/11 | [Installer (.exe)](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-Setup.exe) |
| Android | [APK](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-android-rust.apk) |
| Linux (Debian, Ubuntu) | [.deb](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-amd64.deb) · [.tar.gz](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-x64.tar.gz) |
| macOS | [.zip](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-macos-universal.zip) |

Or get the right one from the **[website](https://rafikuddin.github.io/rmbrowser/)**.

> The Windows installer is not code-signed yet, so Windows may warn about it or block it.

## What's new (December 2026)

- 🛡️ **Stronger ad blocker** — on Android and Windows, stops requests to about 86,000 ad and tracker domains before they are sent; on computers, refuses ad pop-up tabs
- 📥 **Downloads menu on computers** — ⋮ on a file: open it, open its folder, **rename** or delete it
- ⏯️ **Pause, resume or cancel** a running download (Windows)
- 🎬 **Download button on videos** — saves single-file videos and open HLS streams (videos sent in pieces). YouTube, copy-protected and live videos cannot be saved
- 💬 **Ask Claude** — copies a page's text as a ready question for claude.ai, which opens beside the page on computers and in a new tab on Android. You paste and send it; it does not click or type for you. Needs your own claude.ai account
- 🖱️ **Menu for selected text** — right-click it on a computer: copy, copy a link to the highlight, Ask Claude, search, print, reading mode, translate, ad blocker, Inspect. On Android the selection bar gets Ask Claude, Search, Translate and Link to highlight
- 🌐 **Site logos on tabs**
- 🖼️ **Tab preview on hover** (Windows, Linux)
- 🔎 **View page source and QR code** in the right-click menu (computers)
- 🧹 **No more blank tabs** — a tab a site opens only to download a file closes by itself (computers)
- 🗣️ **9 languages** for the browser's menus and main screens

<img src="docs/downloads.png" alt="The Downloads page with the menu of one file open: Open file, Open containing folder, Rename, Delete file" width="640">

## Features

- 🗂️ **Tabs** — private tabs, bookmarks and history; tab groups on Android
- 📥 **Downloads** — search and sort by file type, open a file; on computers also rename or delete it; pause and resume on Windows; a Download button on videos, including open HLS streams
- 🔎 **Address bar** — suggestions from your own sites and your search engine (Google, Bing, DuckDuckGo, Ecosia)
- 📄 **PDF editor** (computers) — edit the text of a line, add text with a choice of font, size, color, bold, italic, underline and alignment (left, center, right, justified), highlights, drawings, a signature or pictures, change the pictures that are already in the file (move, resize, turn, flip, crop, replace, delete), erase or cover things, rotate, delete, reorder and merge pages. Open a PDF with RM Browser from your file manager ("Open with"), save it back to the same file or save a copy. Works offline; the file is not uploaded
- 🛡️ **Built-in blockers** — ads, trackers, pop-ups and cookie banners, plus dark pages. Android blocks the most; no blocker catches every ad
- 📊 **Claude usage tracker** — on claude.ai, shows the chat's length, cache time, how much of the session limit is used and when it resets. Estimates; claude.ai can change
- 🔑 **Passwords and autofill** — kept encrypted on your device
- 🌐 **Translate pages** with Google Translate
- 🗣️ **Browser in 9 languages**: English, বাংলা, हिन्दी, العربية, Español, Français, Português, Русский, 中文 (menus and main screens)
- ☁️ **Backup to your own OneDrive**, with passwords locked by a separate backup password
- 🔄 **Updates** — checks for new builds by itself (on Linux you install them yourself)
- 📱 **On Android** — a top bar above the page (a site's own search box is never hidden under it), a start page with a large search box and shortcuts to your sites, Site controls (the button before the address: connection, cookies and site data, site settings, last visit, about the page), reading mode, listen to a page, voice search and a toolbar shortcut; slide up to put the top bar away and down to bring it back; Safety check (new version, weak or reused passwords, protections) and Default browser in Settings; Accessibility in Settings (default zoom, a remembered zoom for each site, zoom in the menu, force zoom, simplified view); no address bar over Settings

## Install

### Windows 10/11

1. Download [RM-Browser-Setup.exe](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-Setup.exe).
2. Open it and follow the installer. No administrator password is needed.

The installer is not code-signed, so SmartScreen or Smart App Control may stop it.

### Android (10+)

1. Download [the APK](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-android-rust.apk) on your phone.
2. Open it. If Android asks, allow your browser to install apps, then press **Install**.

### Linux (Ubuntu 24.04+, Debian 13+)

```sh
wget -O RM-Browser-linux-amd64.deb https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-amd64.deb
sudo apt install ./RM-Browser-linux-amd64.deb
rm-browser
```

Without installing (needs GTK 3 and WebKitGTK 4.1):

```sh
wget -O RM-Browser-linux-x64.tar.gz https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-x64.tar.gz
mkdir -p rm-browser && tar -xzf RM-Browser-linux-x64.tar.gz -C rm-browser
./rm-browser/usr/bin/rm-browser
```

### macOS (11+)

```sh
curl -LO https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-macos-universal.zip
ditto -x -k RM-Browser-macos-universal.zip /Applications
open "/Applications/RM Browser.app"
```

The app is not notarized by Apple. If you downloaded it with a web browser and macOS blocks it, run this, but only for a copy from this page:

```sh
xattr -dr com.apple.quarantine "/Applications/RM Browser.app"
```

### Uninstall

- **Windows:** Settings → Apps → Installed apps → RM Browser → Uninstall
- **Android:** hold the app icon, then **Uninstall**
- **Linux (.deb):** `sudo apt remove rm-browser`
- **macOS:** drag **RM Browser** from Applications to the Trash

## Build from source

You need [Rust](https://rustup.rs) and Git.

```sh
# Ubuntu / Debian only
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libssl-dev libdbus-1-dev libxdo-dev

git clone https://github.com/rafikuddin/rmbrowser.git
cd rmbrowser
cargo run              # debug build
cargo build --release  # release build
```

Other systems, the Android build and how everything works are in the **[developer notes](DEVELOPMENT.md)**.

## Status

Early builds. Much of it has not been tried on real devices. Found a problem? [Open an issue](https://github.com/rafikuddin/rmbrowser/issues).

## Community

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md)

## Legal

[Privacy Policy](https://rafikuddin.github.io/rmbrowser/privacy.html) · [Terms of Service](https://rafikuddin.github.io/rmbrowser/terms.html) · [Apache License 2.0](LICENSE)

© 2026 The RM Browser Authors

The Android ad blocker uses the domain list of [StevenBlack/hosts](https://github.com/StevenBlack/hosts) (MIT).
