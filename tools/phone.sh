#!/bin/sh
# tools/phone.sh — builds the APK, installs it on the paired phone, starts it, and saves a
# screenshot as shots/phone.png (and logs errors from the page).
set -e
cd "$(dirname "$0")/.."
ADB=/e/Android/Sdk/platform-tools/adb.exe
bash scripts/build-android.sh > "$TEMP/android-build.log" 2>&1 || { grep -E "error" "$TEMP/android-build.log" | head -20; exit 1; }
cp crates/desktop/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk apk/Telinha-debug.apk
$ADB install -r apk/Telinha-debug.apk | tail -1
$ADB logcat -c
$ADB shell am start -n app.telinha.desktop/.MainActivity > /dev/null
sleep ${1:-12}
$ADB exec-out screencap -p > shots/phone.png
$ADB logcat -d -v brief | grep -E "Tauri/Console|FATAL|panicked" | head -10 || true
