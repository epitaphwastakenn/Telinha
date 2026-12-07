// node diff.mjs a.png b.png out.png — per-pixel difference map and how much differs.
import fs from 'node:fs';
import { PNG } from 'pngjs';
const [a, b, out = 'diff.png'] = process.argv.slice(2);
const [A, B] = [a, b].map((f) => PNG.sync.read(fs.readFileSync(f)));
const D = new PNG({ width: A.width, height: A.height });
let differing = 0;
for (let i = 0; i < A.data.length; i += 4) {
  const d = Math.abs(A.data[i] - B.data[i]) + Math.abs(A.data[i + 1] - B.data[i + 1]) + Math.abs(A.data[i + 2] - B.data[i + 2]);
  if (d > 24) differing++;
  const v = Math.min(255, d * 2);
  D.data[i] = v; D.data[i + 1] = v; D.data[i + 2] = v; D.data[i + 3] = 255;
}
fs.writeFileSync(out, PNG.sync.write(D));
console.log(`${((differing / (A.width * A.height)) * 100).toFixed(2)}% of pixels differ`);
