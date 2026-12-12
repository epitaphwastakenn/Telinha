// Port of crates/app/src/changelog.rs (the release notes bundled from `CHANGELOG.md`) and
// of the "Novidades" state of main.rs/whatsnew.rs: what is open, its animation and the
// check that opens it once after an update.

import { approach, onFrame } from './anim.svelte';
import { motionSpeed } from './theme';
import { app } from './state.svelte';

export type Section = 'new' | 'improved' | 'fixed';

export interface Item {
  title: string | null;
  text: string;
}

export interface Release {
  version: string;
  date: string;
  headline: string;
  sections: [Section, Item[]][];
}

function parseItem(line: string): Item {
  // "**Título** — descrição" or plain text.
  if (line.startsWith('**')) {
    const rest = line.slice(2);
    const end = rest.indexOf('**');
    if (end >= 0) {
      const text = rest.slice(end + 2).replace(/^[ —\-:]+/, '').trim();
      return { title: rest.slice(0, end).trim(), text };
    }
  }
  return { title: null, text: line };
}

export function parse(text: string): Release[] {
  const releases: Release[] = [];
  let inComment = false;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (inComment) {
      inComment = !line.includes('-->');
      continue;
    }
    if (line.startsWith('<!--')) {
      inComment = !line.includes('-->');
      continue;
    }
    if (line.startsWith('## ')) {
      const header = line.slice(3);
      const cut = header.indexOf('·');
      const [version, date] = cut >= 0 ? [header.slice(0, cut), header.slice(cut + 1)] : [header, ''];
      releases.push({ version: version.trim(), date: date.trim(), headline: '', sections: [] });
      continue;
    }
    const release = releases[releases.length - 1];
    if (!release) continue;
    if (line.startsWith('> ')) {
      release.headline = line.slice(2).trim();
    } else if (line.startsWith('### ')) {
      const name = line.slice(4).trim().toLowerCase();
      release.sections.push([name === 'novidades' ? 'new' : name === 'melhorias' ? 'improved' : 'fixed', []]);
    } else if (line.startsWith('- ') && release.sections.length > 0) {
      release.sections[release.sections.length - 1][1].push(parseItem(line.slice(2).trim()));
    }
  }
  return releases;
}

let parsed: Promise<Release[]> | null = null;

export function releases(): Promise<Release[]> {
  parsed ??= import('../../../CHANGELOG.md?raw').then((m) => parse(m.default)).catch((e) => {
    parsed = null;
    throw e;
  });
  return parsed;
}

/** "1.2.3" or "1.2.3.4" (a "v" prefix or a "-" suffix ignored; "+" starts the fourth part). */
function parseVersion(value: string): number[] | null {
  const core = value.trim().replace(/^v+/, '').split('-')[0];
  const parts = core.split(/[.+]/).map((p) => (/^\d+$/.test(p) ? Number(p) : NaN));
  if (parts.length === 0 || Number.isNaN(parts[0])) return null;
  const out = [parts[0]];
  for (let i = 1; i < 4; i++) {
    const v = i < parts.length ? parts[i] : 0;
    if (Number.isNaN(v)) return null;
    out.push(v);
  }
  return out;
}

/** `sealscreen_cloud::update::is_newer`. */
export function isNewer(candidate: string, current: string): boolean {
  const a = parseVersion(candidate);
  const b = parseVersion(current);
  if (!a || !b) return false;
  for (let i = 0; i < 4; i++) if (a[i] !== b[i]) return a[i] > b[i];
  return false;
}

/** Releases newer than `since` (all of them when null), newest first. */
export async function since(since: string | null): Promise<Release[]> {
  return (await releases()).filter((release) => since == null || isNewer(release.version, since));
}

class Changelog {
  /** The notes being shown; null when the dialog is closed. */
  open = $state<Release[] | null>(null);
  anim = $state(0);
  checked = false;
}

export const changelog = new Changelog();

/** Shows `list` (Settings → Conta passes `since(null)`). */
export function openChangelog(list: Release[]) {
  if (list.length === 0) return;
  changelog.open = list;
  changelog.anim = 0;
}

export async function openChangelogSince(version: string | null) {
  try {
    openChangelog(await since(version));
  } catch (e) {
    console.error('changelog', e);
  }
}

export const openAllChangelog = () => openChangelogSince(null);

export function closeChangelog() {
  changelog.open = null;
}

/**
 * The check `render` makes once signed in and booted: shows what changed since the version
 * this user last ran (`updatedFrom`: the version the updater says it came from, when it
 * started this process). A fresh install (nothing recorded) just records the version.
 */
export function checkChangelog(updatedFrom: string | null = null) {
  if (!app.account.user || app.boot.booting || changelog.checked || !app.info.version) return;
  changelog.checked = true;
  const previous = updatedFrom ?? app.settings.last_seen_version;
  if (previous && isNewer(app.info.version, previous)) void openChangelogSince(previous);
  if (app.settings.last_seen_version !== app.info.version) {
    app.settings.last_seen_version = app.info.version;
    app.saveSettings();
  }
}

onFrame((dt) => {
  if (changelog.open) changelog.anim = approach(changelog.anim, 1, 9, dt, motionSpeed(app.settings));
});
