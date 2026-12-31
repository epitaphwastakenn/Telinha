// Each profile theme's art (crates/app/src/ui/themes/mod.rs): the nameplate scene, the
// avatar border (behind and in front of the photo) and the card's animated layer.

import { createSubscriber } from 'svelte/reactivity';
import type { Pen } from './pen';
import { splitHue } from './variant';

export interface Art {
  nameplate: (p: Pen, r: number, t: number) => void;
  decoration: (p: Pen, front: boolean, s: number, t: number) => void;
  ambience: (p: Pen, r: number, t: number) => void;
  frame?: (p: Pen, r: number, t: number) => void;
  entrance?: (p: Pen, r: number, k: number) => void;
  entranceTime?: number;
}

/** (theme and nameplate id, decoration id, art) */
const ALL: [string, string, () => Promise<Art>][] = [
  ['galaxia', 'galaxia', () => import('./themes/galaxia')],
  ['aurora', 'aurora', () => import('./themes/aurora')],
  ['por-do-sol', 'por-do-sol', () => import('./themes/por_do_sol')],
  ['brasas', 'fogo', () => import('./themes/brasas')],
  ['oceano', 'oceano', () => import('./themes/oceano')],
  ['sakura', 'sakura', () => import('./themes/sakura')],
  ['neon', 'neon', () => import('./themes/neon')],
  ['vagalumes', 'vagalumes', () => import('./themes/vagalumes')],
  ['ouro', 'ouro', () => import('./themes/ouro')],
  ['coracoes', 'coracoes', () => import('./themes/coracoes')],
  ['neve', 'neve', () => import('./themes/neve')],
  ['tempestade', 'tempestade', () => import('./themes/tempestade')],
  ['arcade', 'arcade', () => import('./themes/arcade')],
  ['arco-iris', 'arco-iris', () => import('./themes/arco_iris')],
  ['eclipse', 'eclipse', () => import('./themes/eclipse')],
  ['gatinho', 'gatinho', () => import('./themes/gatinho')],
  ['hacker', 'hacker', () => import('./themes/hacker')],
  ['astrolabio', 'astrolabio', () => import('./themes/astrolabio')],
  ['prisma', 'prisma', () => import('./themes/prisma')],
  ['outono', 'outono', () => import('./themes/outono')],
  ['rosas', 'rosas', () => import('./themes/rosas')],
  ['ressonancia', 'ressonancia', () => import('./themes/ressonancia')],
];

const loaded = new Map<string, Art>();
const loading = new Set<string>();
const waiting = new Set<() => void>();
const track = createSubscriber((update) => {
  waiting.add(update);
  return () => waiting.delete(update);
});

function art(entry: [string, string, () => Promise<Art>] | undefined): Art | undefined {
  if (!entry) return undefined;
  const [key, , load] = entry;
  const found = loaded.get(key);
  if (found) return found;
  track();
  if (!loading.has(key)) {
    loading.add(key);
    load().then(
      (module) => {
        loaded.set(key, module);
        for (const update of waiting) update();
      },
      (e) => console.error('art', key, e),
    ).finally(() => loading.delete(key));
  }
  return undefined;
}

export function byTheme(id: string): Art | undefined {
  const [base] = splitHue(id);
  return art(ALL.find(([key]) => key === base));
}

export function byDecoration(id: string): Art | undefined {
  const [base] = splitHue(id);
  return art(ALL.find(([, key]) => key === base));
}

export function decorationPending(id: string): boolean {
  const [base] = splitHue(id);
  const entry = ALL.find(([, key]) => key === base);
  return !!entry && !art(entry);
}
