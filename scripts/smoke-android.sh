#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

apk="${1:-crates/desktop/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk}"
adb="${ADB:-adb}"
package=app.telinha.desktop

"$adb" install -r "$apk"
"$adb" logcat -c
"$adb" shell monkey -p "$package" -c android.intent.category.LAUNCHER 1 >/dev/null
sleep "${SMOKE_WAIT:-30}"

crash="$("$adb" logcat -d -b crash | grep -F "$package" || true)"
if [ -n "$crash" ] || ! "$adb" shell pidof "$package" >/dev/null; then
  "$adb" logcat -d -b crash | tail -60 >&2
  echo "Telinha did not stay open after launch." >&2
  exit 1
fi
echo "Telinha opened and stayed open."
