// node crop.mjs a.png b.png x y w h scale out.png  — the same region of two shots side by
// side (a | b | difference), enlarged `scale` times with nearest-neighbour pixels.
import fs from 'node:fs';
import { PNG } from 'pngjs';
const [a, b, x, y, w, h, scale = '3', out = 'crop.png'] = process.argv.slice(2);
const [A, B] = [a, b].map((f) => PNG.sync.read(fs.readFileSync(f)));
const [X, Y, W, H, S] = [x, y, w, h, scale].map(Number);
const img = new PNG({ width: (W * 3 + 8) * S, height: H * S });
const put = (ox, px, py, c) => {
  for (let dy = 0; dy < S; dy++) for (let dx = 0; dx < S; dx++) {
    const i = (((py * S + dy) * img.width) + ox * S + px * S + dx) * 4;
    img.data[i] = c[0]; img.data[i + 1] = c[1]; img.data[i + 2] = c[2]; img.data[i + 3] = 255;
  }
};
const at = (P, px, py) => { const i = ((Y + py) * P.width + X + px) * 4; return [P.data[i], P.data[i + 1], P.data[i + 2]]; };
for (let py = 0; py < H; py++) for (let px = 0; px < W; px++) {
  const ca = at(A, px, py), cb = at(B, px, py);
  put(0, px, py, ca);
  put(W + 4, px, py, cb);
  const d = Math.min(255, (Math.abs(ca[0] - cb[0]) + Math.abs(ca[1] - cb[1]) + Math.abs(ca[2] - cb[2])) * 2);
  put(W * 2 + 8, px, py, [d, d, d]);
}
fs.writeFileSync(out, PNG.sync.write(img));
