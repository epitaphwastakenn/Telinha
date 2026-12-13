import { Pen, TAU, clamp, hash, linear, mix, solid, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.6;

const pink = 0xff3d9a;
const cyan = 0x22e3ff;
const gold = 0xffe14d;
const violet = 0x9d5cff;
const lime = 0x5cff8f;
const dusk = 0x12062e;
const tones = [pink, cyan, gold, violet, lime];
const icons = [
  ['.##.##.', '#######', '#######', '.#####.', '..###..', '...#...'],
  ['...#...', '..###..', '#######', '.#####.', '.#####.', '.##.##.', '.#...#.'],
  ['..##..', '.####.', '######', '######', '.####.', '..##..'],
  ['..#..', '..#..', '#####', '..#..', '..#..'],
];
const stackFrom = 0.22;
const stackTo = 1.72;
const clearFrom = 1.95;
const clearSpan = 1.15;
const flashPart = 0.38;
const boards = new Map<string, Board>();

interface Piece {
  cells: number[];
  tone: number;
  at: number;
  air: number;
  drop: number;
  mid: number;
  low: number;
}

interface Board {
  cols: number;
  rows: number;
  cell: number;
  grid: number[];
  pieces: Piece[];
  groups: [number, number][];
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function boardFor(w: number, h: number): Board {
  const key = `${Math.round(w)}|${Math.round(h)}`;
  const known = boards.get(key);
  if (known) return known;
  const cols = Math.max(Math.round(w / (Math.min(w, h) / 12)), 6);
  const cell = w / cols;
  const rows = Math.ceil(h / cell);
  const grid: number[] = new Array(cols * rows).fill(-1);
  const pieces: Piece[] = [];
  for (let row = 0; row < rows; row++) {
    for (let col = 0; col < cols; col++) {
      if (grid[row * cols + col] >= 0) continue;
      const id = pieces.length;
      const cells = [col, row];
      grid[row * cols + col] = id;
      const want = 2 + Math.floor(hash(id, 1) * 3);
      for (let tries = 0; cells.length / 2 < want && tries < 14; tries++) {
        const pick = Math.floor(hash(id * 31 + tries, 2) * (cells.length / 2)) * 2;
        const [dc, dr] = [[1, 0], [0, 1], [-1, 0]][Math.floor(hash(id * 17 + tries, 3) * 3)];
        const [nc, nr] = [cells[pick] + dc, cells[pick + 1] + dr];
        if (nc < 0 || nc >= cols || nr >= rows || grid[nr * cols + nc] >= 0 || (nr > 0 && grid[(nr - 1) * cols + nc] < 0)) continue;
        grid[nr * cols + nc] = id;
        cells.push(nc, nr);
      }
      const near = new Set<number>();
      for (let i = 0; i < cells.length; i += 2) {
        for (const [dc, dr] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          const [nc, nr] = [cells[i] + dc, cells[i + 1] + dr];
          const other = nc < 0 || nc >= cols || nr < 0 || nr >= rows ? -1 : grid[nr * cols + nc];
          if (other >= 0 && other !== id) near.add(pieces[other].tone);
        }
      }
      let tone = Math.floor(hash(id, 4) * tones.length);
      for (let i = 0; i < tones.length && near.has(tone); i++) tone = (tone + 1) % tones.length;
      const low = Math.min(...cells.filter((_, i) => i % 2 === 1));
      const drop = h - low * cell + cell * 0.5;
      pieces.push({ cells, tone, at: 0, air: 0.14 + 0.2 * (drop / h), drop, mid: (cells.filter((_, i) => i % 2 === 0).reduce((sum, value) => sum + value, 0) / (cells.length / 2) + 0.5) * cell, low });
    }
  }
  const placed = new Set<number>();
  for (let turn = 0; turn < pieces.length; turn++) {
    const ready: number[] = [];
    pieces.forEach((piece, id) => {
      if (placed.has(id)) return;
      for (let i = 0; i < piece.cells.length; i += 2) {
        const under = piece.cells[i + 1] > 0 ? grid[(piece.cells[i + 1] - 1) * cols + piece.cells[i]] : id;
        if (under !== id && !placed.has(under)) return;
      }
      ready.push(id);
    });
    ready.sort((a, b) => pieces[a].low - pieces[b].low);
    const id = ready[Math.floor(hash(turn, 5) ** 1.6 * Math.min(ready.length, 6))];
    placed.add(id);
    pieces[id].at = stackFrom + 0.3 + (stackTo - stackFrom - 0.3) * (turn / (pieces.length - 1)) ** 0.72;
  }
  pieces.sort((a, b) => a.at - b.at);
  for (let i = 0; i < grid.length; i++) grid[i] = -1;
  pieces.forEach((piece, id) => {
    for (let i = 0; i < piece.cells.length; i += 2) grid[piece.cells[i + 1] * cols + piece.cells[i]] = id;
  });
  const groups: [number, number][] = [];
  for (let base = 0, size = 1; base < rows; size = Math.min(size + 1, 4)) {
    const count = Math.min(size, rows - base);
    groups.push([base, count]);
    base += count;
  }
  const made = { cols, rows, cell, grid, pieces, groups };
  if (boards.size > 5) boards.clear();
  boards.set(key, made);
  return made;
}

function blockArt(p: Pen, size: number, tone: number): Sprite | undefined {
  return p.sheet(`arcade-abre-bloco-${tone}`, size, size, (q) => {
    q.rect(size * 0.04, size * 0.04, size * 0.92, size * 0.92, size * 0.14, linear(180, [[0, mix(tone, 0xffffff, 0.55), 1], [0.3, tone, 1], [1, mix(tone, dusk, 0.5), 1]]));
    q.rect(size * 0.2, size * 0.22, size * 0.6, size * 0.58, size * 0.08, linear(180, [[0, mix(tone, dusk, 0.18), 0.5], [1, mix(tone, 0xffffff, 0.25), 0.35]]));
    q.rect(size * 0.13, size * 0.1, size * 0.74, size * 0.1, size * 0.05, solid(0xffffff, 0.42));
  });
}

function iconArt(p: Pen, kind: number, unit: number, tone: number): Sprite | undefined {
  const rows = icons[kind];
  const [cols, lines, pad] = [rows[0].length, rows.length, unit * 2.5];
  return p.sheet(`arcade-abre-icone-${kind}-${tone}`, cols * unit + pad * 2, lines * unit + pad * 2, (q) => {
    q.add(() => q.blob(pad + (cols * unit) / 2, pad + (lines * unit) / 2, cols * unit * 0.85, lines * unit * 0.85, tone, 0.55));
    rows.forEach((row, j) => {
      for (let i = 0; i < cols; i++) if (row[i] === '#') q.rect(pad + i * unit, pad + j * unit, unit * 0.92, unit * 0.92, unit * 0.16, solid(mix(tone, 0xffffff, 0.62 * (1 - j / lines) ** 1.6), 1));
    });
  });
}

function linesArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('arcade-abre-linhas', w, h, (q) => {
    const step = Math.max(Math.round(3 * u), 2);
    for (let y = 0; y < h; y += step) q.rect(0, y, w, step * 0.4, 0, solid(0x05010f, 0.2));
    const dot = step * 4;
    for (let x = dot / 2; x < w; x += dot) for (let y = dot / 2; y < h; y += dot) q.rect(x, y, step * 0.5, step * 0.5, 0, solid(0xc4b5fd, 0.16));
  });
}

function fall(e: number): number {
  return e < 0.72 ? (e / 0.72) ** 2 : 1 - 0.08 * Math.sin(((e - 0.72) / 0.28) * Math.PI);
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const board = boardFor(w, h);
  const { cols, rows, cell, grid, pieces, groups } = board;
  const arts = tones.map((tone) => blockArt(p, cell, tone));
  const step = clearSpan / groups.length;
  const endAt = clearFrom + clearSpan;
  const snap = Math.max(Math.round(2 * u), 1);
  const on = smooth(span(s, 0.04, 0.3)) * (1 - smooth(span(s, endAt - 0.12, endAt + 0.25)));
  const index = s < clearFrom ? -1 : Math.min(Math.floor((s - clearFrom) / step), groups.length);
  let [gone, shift, flashTo, flash] = [0, 0, 0, 0];
  if (index >= groups.length) [gone, shift] = [rows, rows];
  else if (index >= 0) {
    const [base, count] = groups[index];
    const phase = (s - clearFrom - index * step) / step;
    if (phase < flashPart) [gone, shift, flashTo, flash] = [base, base, base + count, 1 - 0.35 * (phase / flashPart)];
    else [gone, shift] = [base + count, base + count * fall((phase - flashPart) / (1 - flashPart))];
  }
  p.rect(0, 0, w, h, 0, linear(180, [[0, dusk, 0.66 * on], [1, 0x260c52, 0.6 * on]]));
  p.add((q) => {
    for (const piece of pieces) {
      const e = (s - piece.at + piece.air) / piece.air;
      if (e <= 0 || e >= 1) continue;
      q.glowBox(piece.mid, h - (piece.low + 1) * cell - piece.drop * (1 - e ** 1.6) - cell * 0.9, cell * 1.1, cell * 2.4, tones[piece.tone], 0.4);
    }
  });
  pieces.forEach((piece, id) => {
    const e = clamp((s - piece.at + piece.air) / piece.air, 0, 1);
    if (e <= 0) return;
    const lift = e < 1 ? -piece.drop * (1 - e ** 1.6) : 0;
    const hit = e < 1 ? 0 : 1 - span(s, piece.at, piece.at + 0.16);
    const seam = solid(mix(tones[piece.tone], dusk, 0.3), 1);
    for (let i = 0; i < piece.cells.length; i += 2) {
      const [col, row] = [piece.cells[i], piece.cells[i + 1]];
      if (row < gone) continue;
      const [x, y] = [col * cell, h - (row + 1 - shift) * cell + lift];
      if (col + 1 < cols && grid[row * cols + col + 1] === id) p.rect(x + cell * 0.5, y + cell * 0.09, cell, cell * 0.82, 0, seam);
      if (row + 1 < rows && grid[(row + 1) * cols + col] === id) p.rect(x + cell * 0.09, y - cell * 0.5, cell * 0.82, cell, 0, seam);
    }
    for (let i = 0; i < piece.cells.length; i += 2) {
      const row = piece.cells[i + 1];
      if (row < gone) continue;
      const [x, y] = [piece.cells[i] * cell, h - (row + 1 - shift) * cell + lift];
      p.stamp(arts[piece.tone], x, y);
      const white = Math.max(0.75 * hit, row < flashTo ? flash : 0);
      if (white > 0.02) p.rect(x + cell * 0.04, y + cell * 0.04, cell * 0.92, cell * 0.92, cell * 0.14, solid(0xffffff, white));
    }
  });
  p.add((q) => {
    for (const piece of pieces) {
      const age = s - piece.at;
      if (age <= 0 || age >= 0.3 || s > clearFrom) continue;
      for (let i = 0; i < 4; i++) {
        const side = i % 2 ? 1 : -1;
        const [x, y] = [piece.mid + side * (cell * 0.5 + (60 + 120 * hash(i, piece.mid)) * u * age), h - piece.low * cell - (40 + 90 * hash(i + 4, piece.mid)) * u * age + 400 * u * age * age];
        q.rect(Math.round(x / snap) * snap, Math.round(y / snap) * snap, 2 * snap, 2 * snap, 0, solid(i < 2 ? 0xffffff : tones[piece.tone], 1 - age / 0.3));
      }
    }
    const shine = span(s, stackTo + 0.02, clearFrom);
    if (shine > 0 && shine < 1) q.placed(w * (-0.4 + 1.8 * shine), h / 2, 1, 0.4, (z) => z.rect(-w * 0.14, -h, w * 0.28, h * 2, 0, linear(90, [[0, 0xffffff, 0], [0.5, 0xffffff, 0.5], [1, 0xffffff, 0]])));
    if (flash > 0) q.glowBox(w / 2, h - ((flashTo - gone) * cell) / 2, w * 0.75, (flashTo - gone) * cell * 1.3, 0xffffff, 0.75 * flash);
  });
  groups.forEach(([base, count], j) => {
    const age = s - (clearFrom + (j + flashPart) * step);
    if (age <= 0 || age >= 0.95) return;
    if (age < 0.62) {
      for (let n = 0; n < count * cols * 2; n++) {
        const [col, row] = [Math.floor(n / 2) % cols, Math.floor(n / 2 / cols)];
        const seed = j * 997 + n;
        const [x0, y0] = [(col + 0.5) * cell, h - (row + 0.5) * cell];
        const x = x0 + ((hash(seed, 11) - 0.5) * 420 * u + (x0 - w / 2) * 1.3) * age;
        const y = y0 - (110 + 400 * hash(seed, 12)) * u * age + 480 * u * age * age;
        const size = Math.max(Math.round((cell * (0.14 + 0.16 * hash(seed, 13))) / snap) * snap, snap);
        p.rect(Math.round(x / snap) * snap, Math.round(y / snap) * snap, size, size, 0, solid(n % 2 ? tones[pieces[grid[(base + row) * cols + col]].tone] : 0xffffff, 1 - span(age, 0.3, 0.62)));
      }
    }
    for (let n = 0; n < 2 + Math.min(count, 2); n++) {
      const seed = j * 31 + n;
      const [x, y] = [w * (0.14 + 0.72 * hash(seed, 21)) + (hash(seed, 22) - 0.5) * 150 * u * age, h - (count * cell) / 2 - (300 + 220 * hash(seed, 23)) * u * age + 330 * u * age * age];
      const unit = Math.max(Math.round(cell * 0.13), 2);
      p.stampAt(iconArt(p, (j + n) % 3, unit, [pink, gold, cyan][(j + n) % 3]), Math.round(x / snap) * snap, Math.round(y / snap) * snap, 1, 0, (1 - span(age, 0.6, 0.95)) * (age > 0.7 && Math.floor(age * 30) % 2 ? 0.4 : 1));
    }
  });
  for (let i = 0; i < 16; i++) {
    const age = s - (clearFrom - 0.1 + (clearSpan + 0.35) * hash(i, 31));
    if (age <= 0 || age >= 0.32) continue;
    const unit = Math.max(Math.round(cell * 0.1), 2) * (age < 0.07 || age > 0.24 ? 0.6 : 1);
    p.stampAt(iconArt(p, 3, Math.max(Math.round(cell * 0.1), 2), [0xffffff, cyan, gold][i % 3]), w * (0.08 + 0.84 * hash(i, 32)), h * (0.08 + 0.84 * hash(i, 33)), unit / Math.max(Math.round(cell * 0.1), 2));
  }
  const win = s - endAt;
  if (win > 0 && win < 0.6) {
    p.add((q) => q.rect(0, 0, w, h, 0, solid(cyan, 0.3 * (1 - span(win, 0, 0.25)) ** 2)));
    for (let ring = 0; ring < 3; ring++) {
      const e = clamp((win - ring * 0.07) / 0.5, 0, 1);
      if (e <= 0 || e >= 1) continue;
      for (let i = 0; i < 26; i++) {
        const aim = (i / 26) * TAU + ring * 0.4;
        const far = Math.max(w, h) * (0.2 + 0.22 * ring) * (1 - (1 - e) ** 2.4);
        const size = Math.max(Math.round((cell * 0.2 * (1 - 0.5 * e)) / snap) * snap, snap);
        p.rect(Math.round((w / 2 + Math.cos(aim) * far) / snap) * snap, Math.round((h / 2 + Math.sin(aim) * far * 0.9) / snap) * snap, size, size, 0, solid(tones[(i + ring) % tones.length], 1 - e ** 2));
      }
    }
  }
  p.stamp(linesArt(p, u), 0, 0, on);
  if (s < 0.3) p.add((q) => {
    const [wide, tall] = [w * smooth(span(s, 0, 0.12)), Math.max(2 * u, h * smooth(span(s, 0.1, 0.3)))];
    q.rect(w / 2 - wide / 2, h / 2 - tall / 2, wide, tall, 0, solid(0xc8f6ff, 0.9 * (1 - span(s, 0.12, 0.3)) ** 1.5));
  });
  edgeFlash(p, r, span(s, endAt, entranceTime), cyan, 1);
  edgeFlash(p, r, span(s, endAt + 0.08, entranceTime), pink, 0.6);
}
