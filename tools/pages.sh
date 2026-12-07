#!/bin/sh
# tools/pages.sh name "clicks" [wait] — the same clicks in the GPUI app and the port, a
# shot of each (shots/ref-<name>.png, port-<name>.png), their difference, and the two
# stacked in shots/cmp-<name>.png. The GPUI app now and then misses a posted click, so its
# shot is taken again (up to three times) while the two are far apart.
cd "$(dirname "$0")/../shots"
name=$1; clicks=$2; wait=${3:-2500}
shot() {
  exe="E:\Source\SealScreen - Svelte\target\release\Telinha.exe"
  [ $1 = ref ] && exe="E:\Source\SealScreen\target\release\Telinha.exe"
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File ../tools/shot.ps1 -Exe "$exe" -Out $1-$name.png -Wait 8 -Clicks "$clicks" -ClickWait $wait >/dev/null
}
shot port
for try in 1 2 3; do
  shot ref
  differ=$(node ../tools/diff.mjs ref-$name.png port-$name.png diff-$name.png)
  pct=${differ%%.*}
  [ "$pct" -lt 45 ] && break
done
echo "$name: $differ"
node -e "
const {PNG}=require('../tools/node_modules/pngjs');const fs=require('fs');
const [a,b]=['ref-$name.png','port-$name.png'].map(f=>PNG.sync.read(fs.readFileSync(f)));const W=a.width,H=a.height;const o=new PNG({width:W,height:H*2+10});
o.data.fill(255);PNG.bitblt(a,o,0,0,W,H,0,0);PNG.bitblt(b,o,0,0,W,H,0,H+10);fs.writeFileSync('cmp-$name.png',PNG.sync.write(o));"
