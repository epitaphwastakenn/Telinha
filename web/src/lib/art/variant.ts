export function splitHue(id: string): [string, number] {
  const found = /^(.+)-h(\d{1,3})$/.exec(id);
  return found ? [found[1], Number(found[2]) % 360] : [id, 0];
}

export function withHue(id: string, hue: number): string {
  const turn = ((Math.round(hue) % 360) + 360) % 360;
  const [base] = splitHue(id);
  return turn ? `${base}-h${turn}` : base;
}

export function baseOf(id: string | null | undefined): string | null {
  return id ? splitHue(id)[0] : null;
}

export function hueOf(id: string | null | undefined): number {
  return id ? splitHue(id)[1] : 0;
}

const shifted = new Map<number, number>();

export function hueShift(color: number, deg: number): number {
  const turn = ((Math.round(deg) % 360) + 360) % 360;
  if (!turn) return color;
  const key = (color & 0xffffff) * 360 + turn;
  const cached = shifted.get(key);
  if (cached !== undefined) return cached;
  const [r, g, b] = [((color >>> 16) & 255) / 255, ((color >>> 8) & 255) / 255, (color & 255) / 255];
  const [max, min] = [Math.max(r, g, b), Math.min(r, g, b)];
  const light = (max + min) / 2;
  const d = max - min;
  let out = color & 0xffffff;
  if (d > 0.004) {
    const sat = d / (1 - Math.abs(2 * light - 1));
    const base = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    const h = (base * 60 + turn) % 360;
    const c = (1 - Math.abs(2 * light - 1)) * sat;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = light - c / 2;
    const [r1, g1, b1] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
    out = (Math.round(Math.min(Math.max(r1 + m, 0), 1) * 255) << 16) | (Math.round(Math.min(Math.max(g1 + m, 0), 1) * 255) << 8) | Math.round(Math.min(Math.max(b1 + m, 0), 1) * 255);
  }
  if (shifted.size > 6000) shifted.clear();
  shifted.set(key, out);
  return out;
}
