#!/usr/bin/env bash
# Builds the Android APK (debug-signed, arm64) from Git Bash on Windows.
#   scripts/build-android.sh            -> aarch64 debug APK
#   scripts/build-android.sh --release  -> aarch64 release APK, signed with the key from scripts/new-android-key.mjs
#
# Needs: Android SDK + NDK, JDK 21, cmake, and Ninja (Visual Studio ships one). The paths
# below are this PC's; override them from the environment.
set -euo pipefail
cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-E:\\Android\\Sdk}"
export NDK_HOME="${NDK_HOME:-E:\\Android\\Sdk\\ndk\\29.0.14206865}"
# libopus (the `opusic-sys` crate) reads this one and builds with the NDK's cmake toolchain.
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$NDK_HOME}"
export ANDROID_PLATFORM="${ANDROID_PLATFORM:-android-24}"
export JAVA_HOME="${JAVA_HOME:-C:\\Program Files\\Java\\jdk-21.0.10}"
# Without Ninja, cmake picks the Visual Studio generator, which cannot target Android.
if ! command -v ninja >/dev/null; then
  export PATH="/e/VisualStudio/2022/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake/Ninja:$PATH"
fi

# The dev profile's debug info would make the APK ~480 MB (AGP cannot strip it on Windows).
export CARGO_PROFILE_DEV_DEBUG=0
# Optimized for size and stripped even in the debug-signed build: unoptimized Rust is slow
# on a phone, and the APK stays small enough to send to it.
export CARGO_PROFILE_DEV_OPT_LEVEL=${CARGO_PROFILE_DEV_OPT_LEVEL:-s}
export CARGO_PROFILE_DEV_STRIP=${CARGO_PROFILE_DEV_STRIP:-symbols}
# The release build is optimized for size too, and drops the unwind tables (.eh_frame):
# with panic = "abort" (set in [profile.release]) nothing unwinds.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=${CARGO_PROFILE_RELEASE_OPT_LEVEL:-s}

mode=--debug
if [ "${1:-}" = "--release" ]; then
  mode=
  export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C force-unwind-tables=no"
fi

cd crates/desktop
../../web/node_modules/.bin/tauri android build --apk --target aarch64 $mode

if [ -z "$mode" ] && [ ! -f gen/android/app/proguard-tauri.pro ]; then
  echo "gen/android/app/proguard-tauri.pro is missing: R8 strips TauriActivity.getPluginManager and this APK crashes on launch. Rebuild with a target directory of its own so Tauri's build script runs again." >&2
  exit 1
fi
