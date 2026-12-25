#!/bin/sh
# Starts the Rust phone app on the emulator that is running and looks at what it logs.
# Argument: the folder with the .apk. Writes smoke-log.txt (what the app and Android's crash reports said) and smoke.png
# (the screen) in the current folder. Exit code 0 only when the app started, showed its first page and did not crash.
APK=$(ls "$1"/RM-Browser-android-rust*.apk 2>/dev/null | head -1)
PKG=app.rmbrowser.rust
fail=0

if [ -z "$APK" ]; then
  echo "FAIL: no RM-Browser-android-rust*.apk in $1"
  exit 1
fi
adb wait-for-device
adb install -r "$APK" || { echo "FAIL: the app could not be installed"; exit 1; }
adb logcat -c
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1
sleep 30

adb logcat -d > full-log.txt
grep -E "RMBrowser|AndroidRuntime|FATAL|UnsatisfiedLink|rm_phone|libc.*Fatal|DEBUG" full-log.txt > smoke-log.txt
adb exec-out screencap -p > smoke.png
echo "----- log of the app"
cat smoke-log.txt
echo "----- checks"

PID=$(adb shell pidof "$PKG" | tr -d '\r')
if [ -n "$PID" ]; then
  echo "ok: the app is running"
else
  echo "FAIL: the app is not running"
  fail=1
  # Android's own lines about why the process went away (a kill or an exit leaves no crash report).
  echo "----- what Android said about it"
  grep -E "$PKG|lowmemorykiller|WIN DEATH|system_server" full-log.txt | tail -40
  adb shell dumpsys activity exit-info "$PKG" | tr -d '\r' | head -30
fi
if grep -q "Process: $PKG" full-log.txt; then echo "FAIL: the app crashed (see the log above)"; fail=1; else echo "ok: no crash report"; fi
if grep -q "RMBrowser.*web view created" smoke-log.txt; then echo "ok: the web view was created"; else echo "FAIL: the web view was not created"; fail=1; fi
if grep -q "RMBrowser.*page finished http://app.localhost/newtab" smoke-log.txt; then echo "ok: the new tab page loaded"; else echo "FAIL: the new tab page did not load"; fail=1; fi
exit $fail
