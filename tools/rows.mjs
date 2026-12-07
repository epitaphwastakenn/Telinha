// node rows.mjs a.png b.png x0 x1 y0 y1 — per row, how much ink each shot has in the
// box (sum of luminance above the row's background), to compare baselines.
import fs from 'node:fs';
import { PNG } from 'pngjs';
const [a, b, x0, x1, y0, y1] = process.argv.slice(2);
const shots = [a, b].map((f) => PNG.sync.read(fs.readFileSync(f)));
for (let y = +y0; y <= +y1; y++) {
  const ink = shots.map((P) => {
    let sum = 0;
    for (let x = +x0; x <= +x1; x++) {
      const i = (y * P.width + x) * 4;
      sum += (P.data[i] + P.data[i + 1] + P.data[i + 2]) / 3;
    }
    return Math.round(sum / (+x1 - +x0 + 1));
  });
  console.log(y, ink.join('\t'), '#'.repeat(ink[0] / 4), '|', '#'.repeat(ink[1] / 4));
}
