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

## Features

- 🗂️ **Tabs** — private tabs, bookmarks, history and downloads; tab groups on Android
- 🔎 **Address bar** — suggestions from your own sites and your search engine (Google, Bing, DuckDuckGo, Ecosia)
- 🛡️ **Built-in blockers** — ads, trackers, pop-ups and cookie banners, plus dark pages
- 🔑 **Passwords and autofill** — kept encrypted on your device
- 🌐 **Translate pages** with Google Translate
- ☁️ **Backup to your own OneDrive**, with passwords locked by a separate backup password
- 🔄 **Updates** — checks for new builds by itself (on Linux you install them yourself)
- 📱 **On Android** — reading mode, listen to a page, voice search and a toolbar shortcut

## Build from source

```sh
cargo run             # debug build
cargo build --release
```

The libraries each system needs, the Android build and how everything works are in the **[developer notes](DEVELOPMENT.md)**.

## Status

Early builds. Much of it has not been tried on real devices. Found a problem? [Open an issue](https://github.com/rafikuddin/rmbrowser/issues).

## Legal

[Privacy Policy](https://rafikuddin.github.io/rmbrowser/privacy.html) · [Terms of Service](https://rafikuddin.github.io/rmbrowser/terms.html) · [Apache License 2.0](LICENSE)

© 2026 The RM Browser Authors
