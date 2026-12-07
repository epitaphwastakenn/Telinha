// Each profile theme's art (crates/app/src/ui/themes/mod.rs): the nameplate scene, the
// avatar border (behind and in front of the photo) and the card's animated layer.

import type { Pen } from './pen';
import * as galaxia from './themes/galaxia';
import * as aurora from './themes/aurora';
import * as por_do_sol from './themes/por_do_sol';
import * as brasas from './themes/brasas';
import * as oceano from './themes/oceano';
import * as sakura from './themes/sakura';
import * as neon from './themes/neon';
import * as vagalumes from './themes/vagalumes';
import * as ouro from './themes/ouro';
import * as coracoes from './themes/coracoes';
import * as neve from './themes/neve';
import * as tempestade from './themes/tempestade';
import * as arcade from './themes/arcade';
import * as arco_iris from './themes/arco_iris';
import * as eclipse from './themes/eclipse';
import * as gatinho from './themes/gatinho';
import * as hacker from './themes/hacker';
import * as astrolabio from './themes/astrolabio';

export interface Art {
  nameplate: (p: Pen, r: number, t: number) => void;
  decoration: (p: Pen, front: boolean, s: number, t: number) => void;
  ambience: (p: Pen, r: number, t: number) => void;
}

/** (theme and nameplate id, decoration id, art) */
const ALL: [string, string, Art][] = [
  ['galaxia', 'galaxia', galaxia],
  ['aurora', 'aurora', aurora],
  ['por-do-sol', 'por-do-sol', por_do_sol],
  ['brasas', 'fogo', brasas],
  ['oceano', 'oceano', oceano],
  ['sakura', 'sakura', sakura],
  ['neon', 'neon', neon],
  ['vagalumes', 'vagalumes', vagalumes],
  ['ouro', 'ouro', ouro],
  ['coracoes', 'coracoes', coracoes],
  ['neve', 'neve', neve],
  ['tempestade', 'tempestade', tempestade],
  ['arcade', 'arcade', arcade],
  ['arco-iris', 'arco-iris', arco_iris],
  ['eclipse', 'eclipse', eclipse],
  ['gatinho', 'gatinho', gatinho],
  ['hacker', 'hacker', hacker],
  ['astrolabio', 'astrolabio', astrolabio],
];

export function byTheme(id: string): Art | undefined {
  return ALL.find(([key]) => key === id)?.[2];
}

export function byDecoration(id: string): Art | undefined {
  return ALL.find(([, key]) => key === id)?.[2];
}
