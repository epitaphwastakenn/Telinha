// node shift.mjs ref.png port.png dump.txt — for each text box of the port's dump, the
// vertical shift (port minus ref, px) that best lines its ink up with the reference.
import fs from 'node:fs';
import { PNG } from 'pngjs';
const [a, b, d] = process.argv.slice(2);
const [A, B] = [a, b].map((f) => PNG.sync.read(fs.readFileSync(f)));
const lum = (P, x, y) => { const i = (y * P.width + x) * 4; return (P.data[i] + P.data[i + 1] + P.data[i + 2]) / 3; };
for (const line of fs.readFileSync(d, 'utf8').split('\n')) {
  const m = line.match(/^(.*)\|box ([\d.-]+),([\d.-]+),([\d.]+)x([\d.]+)\|text ([\d.-]+)-([\d.-]+)\|(.*)$/);
  if (!m) continue;
  const [x, y, w, h] = [+m[2], +m[3], +m[4], +m[5]];
  const x0 = Math.max(0, Math.round(x)), x1 = Math.min(A.width - 1, Math.round(x + w) - 1);
  const y0 = Math.max(3, Math.floor(y)), y1 = Math.min(A.height - 4, Math.ceil(y + h));
  if (x1 - x0 < 4 || y1 - y0 < 4) continue;
  const prof = (P) => { const r = []; for (let yy = y0 - 3; yy <= y1 + 3; yy++) { let s = 0; for (let xx = x0; xx <= x1; xx++) s += lum(P, xx, yy); r.push(s / (x1 - x0 + 1)); } return r; };
  const pa = prof(A), pb = prof(B);
  let best = 0, bestErr = Infinity, errs = {};
  for (let k = -3; k <= 3; k++) {
    let e = 0;
    for (let i = 3; i < pa.length - 3; i++) e += Math.abs(pa[i] - pb[i + k]);
    errs[k] = e; if (e < bestErr) { bestErr = e; best = k; }
  }
  const conf = (errs[0] - bestErr).toFixed(0);
  console.log(String(best).padStart(2), conf.padStart(5), (y % 1).toFixed(2), m[1].slice(0, 26).padEnd(26), y.toFixed(2), m[8]);
}
