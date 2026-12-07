#!/usr/bin/env bash
# Builds the port and screenshots it next to the GPUI reference:
#   tools/port.sh <name> [wait] [--ref]   → shots/port-<name>.png (and shots/ref-<name>.png with --ref)
set -e
cd "$(dirname "$0")/.."
name=${1:-a}; wait=${2:-8}
(cd web && npm run build --silent >/dev/null)
cargo build -p telinha-desktop --release 2>&1 | grep -E "^error" -A8 && exit 1
cd shots
if [[ " $* " == *" --ref "* ]]; then
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File ../tools/shot.ps1 -Exe "E:\Source\SealScreen\target\release\Telinha.exe" -Out ref-$name.png -Wait $wait
fi
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ../tools/shot.ps1 -Exe "E:\Source\SealScreen - Svelte\target\release\Telinha.exe" -Out port-$name.png -Wait $wait
[ -f ref-$name.png ] && node ../tools/diff.mjs ref-$name.png port-$name.png diff-$name.png
