export interface Pixels {
  data: Uint8ClampedArray;
  width: number;
  height: number;
}

export type Backdrop = [number, number, number];

const near = 48;
const far = 110;
const solidShare = 0.55;
const sampled = 8;

function ring(width: number, height: number, visit: (pixel: number) => void) {
  for (let x = 0; x < width; x++) {
    visit(x);
    if (height > 1) visit((height - 1) * width + x);
  }
  for (let y = 1; y < height - 1; y++) {
    visit(y * width);
    if (width > 1) visit(y * width + width - 1);
  }
}

function gap(data: Uint8ClampedArray, pixel: number, color: Backdrop): number {
  const i = pixel * 4;
  const [r, g, b] = [data[i] - color[0], data[i + 1] - color[1], data[i + 2] - color[2]];
  return r * r + g * g + b * b;
}

export function solidBackdrop(frames: Pixels[]): Backdrop | null {
  if (frames.length === 0) return null;
  const stride = Math.max(1, Math.ceil(frames.length / sampled));
  const picked = frames.filter((_, index) => index % stride === 0);
  const bins = new Map<number, [number, number, number, number]>();
  let total = 0;
  let clear = 0;
  for (const { data, width, height } of picked) {
    ring(width, height, (pixel) => {
      const i = pixel * 4;
      total++;
      if (data[i + 3] < 128) {
        clear++;
        return;
      }
      const key = ((data[i] >> 3) << 10) | ((data[i + 1] >> 3) << 5) | (data[i + 2] >> 3);
      const bin = bins.get(key) ?? [0, 0, 0, 0];
      bin[0]++;
      bin[1] += data[i];
      bin[2] += data[i + 1];
      bin[3] += data[i + 2];
      bins.set(key, bin);
    });
  }
  if (total === 0 || clear > total * 0.5) return null;
  let best: [number, number, number, number] | null = null;
  for (const bin of bins.values()) if (!best || bin[0] > best[0]) best = bin;
  if (!best) return null;
  const color: Backdrop = [Math.round(best[1] / best[0]), Math.round(best[2] / best[0]), Math.round(best[3] / best[0])];
  let hits = 0;
  for (const { data, width, height } of picked) {
    ring(width, height, (pixel) => {
      if (data[pixel * 4 + 3] >= 128 && gap(data, pixel, color) <= near * near) hits++;
    });
  }
  return hits >= total * solidShare ? color : null;
}

export function cutBackdrop(frame: Pixels, color: Backdrop) {
  const { data, width, height } = frame;
  const count = width * height;
  if (count === 0) return;
  const gone = new Uint8Array(count);
  const stack = new Int32Array(count);
  let top = 0;
  const reach = (pixel: number) => {
    if (gone[pixel]) return;
    if (data[pixel * 4 + 3] >= 8 && gap(data, pixel, color) > near * near) return;
    gone[pixel] = 1;
    stack[top++] = pixel;
  };
  ring(width, height, reach);
  while (top > 0) {
    const pixel = stack[--top];
    const x = pixel % width;
    if (x > 0) reach(pixel - 1);
    if (x < width - 1) reach(pixel + 1);
    if (pixel >= width) reach(pixel - width);
    if (pixel < count - width) reach(pixel + width);
  }
  for (let pixel = 0; pixel < count; pixel++) {
    const alpha = pixel * 4 + 3;
    if (gone[pixel]) {
      data[alpha] = 0;
      continue;
    }
    const x = pixel % width;
    const edge = (x > 0 && gone[pixel - 1]) || (x < width - 1 && gone[pixel + 1]) || (pixel >= width && gone[pixel - width]) || (pixel < count - width && gone[pixel + width]);
    if (!edge) continue;
    const away = Math.sqrt(gap(data, pixel, color));
    if (away < far) data[alpha] = Math.round((data[alpha] * (away - near)) / (far - near));
  }
}
