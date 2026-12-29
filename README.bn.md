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

কম্পিউটার ও ফোনের জন্য ছোট, দ্রুত ও ওপেন সোর্স একটি ওয়েব ব্রাউজার, Rust ভাষায় তৈরি।

<a href="https://rafikuddin.github.io/rmbrowser/"><img src="docs/banner.png" alt="RM Browser on a computer and on a phone" width="100%"></a>

</div>

## ডাউনলোড

| সিস্টেম | ফাইল |
| --- | --- |
| Windows 10/11 | [Installer (.exe)](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-Setup.exe) |
| Android | [APK](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-android-rust.apk) |
| Linux (Debian, Ubuntu) | [.deb](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-amd64.deb) · [.tar.gz](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-x64.tar.gz) |
| macOS | [.zip](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-macos-universal.zip) |

অথবা **[ওয়েবসাইট](https://rafikuddin.github.io/rmbrowser/)** থেকে আপনার ডিভাইসের ফাইলটি নিন।

> Windows ইনস্টলারটিতে এখনো কোড সাইন করা হয়নি, তাই Windows সতর্ক করতে বা আটকে দিতে পারে।

## নতুন কী (ডিসেম্বর ২০২৬)

- 🛡️ **আরও শক্তিশালী অ্যাড ব্লকার** — Android ও Windows-এ প্রায় ৮৬,০০০ বিজ্ঞাপন ও ট্র্যাকার ডোমেইনের অনুরোধ পাঠানোর আগেই আটকে দেয়; কম্পিউটারে বিজ্ঞাপনের পপ-আপ ট্যাব খুলতে দেয় না
- 📥 **কম্পিউটারে ডাউনলোড মেনু** — ফাইলের পাশের ⋮ থেকে ফাইল বা ফোল্ডার খোলা, **নাম বদলানো** বা মুছে ফেলা
- ⏯️ চলমান ডাউনলোড **থামানো, আবার শুরু** বা বাতিল করা (Windows)
- 🎬 **ভিডিওতে ডাউনলোড বাটন** — একক ফাইলের ভিডিও এবং খোলা HLS স্ট্রিম (টুকরো টুকরো করে আসা ভিডিও) সেভ হয়। YouTube, কপি-সুরক্ষিত ও লাইভ ভিডিও সেভ করা যায় না
- 💬 **Ask Claude** — পেজের লেখা প্রশ্নসহ কপি করে; কম্পিউটারে পেজের পাশে আর Android-এ নতুন ট্যাবে claude.ai খোলে। আপনি পেস্ট করে পাঠাবেন; এটি আপনার হয়ে ক্লিক বা টাইপ করে না। নিজের claude.ai অ্যাকাউন্ট লাগবে
- 🖱️ **লেখা বাছাই করলে মেনু** — কম্পিউটারে রাইট-ক্লিক করলে: কপি, হাইলাইটের লিংক, Ask Claude, সার্চ, প্রিন্ট, রিডিং মোড, অনুবাদ, অ্যাড ব্লকার, Inspect। Android-এ বাছাইয়ের বারে: Ask Claude, Search, Translate, Link to highlight
- 🌐 **ট্যাবে সাইটের লোগো**
- 🖼️ **ট্যাবে মাউস রাখলে প্রিভিউ** (Windows, Linux)
- 🔎 **ডান ক্লিকে পেজের সোর্স ও QR কোড** (কম্পিউটার)
- 🧹 **আর ফাঁকা ট্যাব নয়** — শুধু ফাইল ডাউনলোডের জন্য সাইট যে ট্যাব খোলে, তা নিজে থেকেই বন্ধ হয় (কম্পিউটারে)
- 🗣️ ব্রাউজারের মেনু ও প্রধান স্ক্রিন **৯টি ভাষায়**

<img src="docs/downloads.png" alt="ডাউনলোড পেজে একটি ফাইলের মেনু: Open file, Open containing folder, Rename, Delete file" width="640">

## সুবিধাসমূহ

- 🗂️ **ট্যাব** — প্রাইভেট ট্যাব, বুকমার্ক ও হিস্টরি; Android-এ ট্যাব গ্রুপ
- 📥 **ডাউনলোড** — ফাইল খোঁজা ও ধরন অনুযায়ী দেখা, ফাইল খোলা; কম্পিউটারে নাম বদলানো বা মুছে ফেলাও যায়; Windows-এ ডাউনলোড থামিয়ে আবার চালু করা যায়; ভিডিওতে ডাউনলোড বাটন (খোলা HLS স্ট্রিমও)
- 🔎 **অ্যাড্রেস বার** — আপনার দেখা সাইট ও সার্চ ইঞ্জিনের (Google, Bing, DuckDuckGo, Ecosia) সাজেশন
- 🛡️ **বিল্ট-ইন ব্লকার** — বিজ্ঞাপন, ট্র্যাকার, পপ-আপ ও কুকি ব্যানার বন্ধ করে; পেজ ডার্ক করা যায়। Android-এ সবচেয়ে বেশি আটকায়; কোনো ব্লকারই সব বিজ্ঞাপন ধরতে পারে না
- 📊 **Claude ব্যবহার ট্র্যাকার** — claude.ai-তে চ্যাটের দৈর্ঘ্য, ক্যাশ সময়, সেশন সীমার ব্যবহার ও রিসেটের সময় দেখায় (আনুমানিক)
- 🔑 **পাসওয়ার্ড ও অটোফিল** — আপনার ডিভাইসে এনক্রিপ্ট করে রাখা হয়
- 🌐 Google Translate দিয়ে **পেজ অনুবাদ**
- 🗣️ **৯টি ভাষায় ব্রাউজার**: English, বাংলা, हिन्दी, العربية, Español, Français, Português, Русский, 中文 (মেনু ও প্রধান স্ক্রিন)
- ☁️ **নিজের OneDrive-এ ব্যাকআপ**, পাসওয়ার্ড আলাদা ব্যাকআপ পাসওয়ার্ড দিয়ে সুরক্ষিত
- 🔄 **আপডেট** — নতুন সংস্করণ নিজে থেকেই খোঁজে (Linux-এ নিজে ইনস্টল করতে হয়)
- 📱 **Android-এ** — রিডিং মোড, পেজ পড়ে শোনা, ভয়েস সার্চ ও টুলবার শর্টকাট

## ইনস্টল

### Windows 10/11

1. [RM-Browser-Setup.exe](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-Setup.exe) ডাউনলোড করুন।
2. ফাইলটি খুলে ইনস্টলারের ধাপগুলো অনুসরণ করুন। অ্যাডমিন পাসওয়ার্ড লাগে না।

ইনস্টলারটি কোড সাইন করা নয়, তাই SmartScreen বা Smart App Control এটি আটকাতে পারে।

### Android (10+)

1. ফোনে [APK ফাইলটি](https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-android-rust.apk) ডাউনলোড করুন।
2. ফাইলটি খুলুন। Android জানতে চাইলে আপনার ব্রাউজারকে অ্যাপ ইনস্টলের অনুমতি দিন, তারপর **Install** চাপুন।

### Linux (Ubuntu 24.04+, Debian 13+)

```sh
wget -O RM-Browser-linux-amd64.deb https://github.com/rafikuddin/rmbrowser/releases/download/latest/RM-Browser-linux-amd64.deb
sudo apt install ./RM-Browser-linux-amd64.deb
rm-browser
```

ইনস্টল ছাড়া চালাতে (GTK 3 ও WebKitGTK 4.1 লাগবে):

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

অ্যাপটি Apple-এর নোটারাইজ করা নয়। ওয়েব ব্রাউজার দিয়ে ডাউনলোডের পর macOS আটকালে নিচের কমান্ডটি চালান, তবে শুধু এই পেজ থেকে নেওয়া ফাইলের জন্য:

```sh
xattr -dr com.apple.quarantine "/Applications/RM Browser.app"
```

### আনইনস্টল

- **Windows:** Settings → Apps → Installed apps → RM Browser → Uninstall
- **Android:** অ্যাপ আইকন চেপে ধরে **Uninstall** চাপুন
- **Linux (.deb):** `sudo apt remove rm-browser`
- **macOS:** Applications থেকে **RM Browser** টেনে Trash-এ ফেলুন

## সোর্স থেকে বিল্ড

[Rust](https://rustup.rs) ও Git লাগবে।

```sh
# Ubuntu / Debian এর জন্য
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libssl-dev libdbus-1-dev libxdo-dev

git clone https://github.com/rafikuddin/rmbrowser.git
cd rmbrowser
cargo run              # debug build
cargo build --release  # release build
```

অন্য সিস্টেম, Android বিল্ড ও বিস্তারিত নিয়ম **[ডেভেলপার নোটে](DEVELOPMENT.md)** আছে (ইংরেজিতে)।

## অবস্থা

এটি প্রাথমিক সংস্করণ। অনেক কিছুই এখনো আসল ডিভাইসে পরীক্ষা করা হয়নি। সমস্যা পেলে [issue খুলুন](https://github.com/rafikuddin/rmbrowser/issues)।

## কমিউনিটি

[অবদান রাখার নিয়ম](CONTRIBUTING.md) · [আচরণবিধি](CODE_OF_CONDUCT.md) · [নিরাপত্তা](SECURITY.md) (ইংরেজিতে)

## আইনি তথ্য

[প্রাইভেসি পলিসি](https://rafikuddin.github.io/rmbrowser/privacy.html) · [ব্যবহারের শর্ত](https://rafikuddin.github.io/rmbrowser/terms.html) · [Apache License 2.0](LICENSE)

© 2026 The RM Browser Authors

Android-এর অ্যাড ব্লকার [StevenBlack/hosts](https://github.com/StevenBlack/hosts) (MIT)-এর ডোমেইন তালিকা ব্যবহার করে।
