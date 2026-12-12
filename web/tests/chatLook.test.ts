import assert from 'node:assert/strict';
import { test } from 'node:test';
import { findLinks, isJumbo, renderMentions } from '../src/lib/chatText.ts';
import { parseMarkup, plainPreview } from '../src/lib/markup.ts';
import { stampsOf } from '../src/lib/chat/dates.ts';
import { createLooks, cutSpan, previewText, shown, type LookSource, type LookTools } from '../src/lib/chat/look.ts';

const tools: LookTools = { renderMentions, findLinks, isJumbo, parseMarkup, plainPreview, stampsOf };
const names: Record<string, string> = { ana: 'Ana', bia: 'Bia' };
const nameOf = (user: string) => names[user] ?? null;
const at = new Date(2026, 5, 10, 8, 3).getTime();
const message = (id: string, content: string, more: Partial<LookSource> = {}): LookSource => ({ id, content, edited_at: null, created_at: at, gif: null, ...more });

test('shown text resolves mentions and finds links', () => {
  const base = shown('oi <@ana> veja https://exemplo.com/a', nameOf, tools);
  assert.equal(base.text, 'oi @Ana veja https://exemplo.com/a');
  assert.deepEqual(base.mentions, [{ start: 3, end: 7, user: 'ana' }]);
  assert.equal(base.links.length, 1);
  assert.equal(base.text.slice(base.links[0].start, base.links[0].end), 'https://exemplo.com/a');
  assert.equal(shown('<@zzz>', nameOf, tools).text, '@alguém');
});

test('preview keeps names and drops markup', () => {
  assert.equal(previewText('**oi** <@bia>', nameOf, tools), 'oi @Bia');
});

test('spans are cut at links and mentions', () => {
  const base = shown('a <@ana> b', nameOf, tools);
  const span = { text: base.text, start: 0, bold: false, italic: false, underline: false, strike: false, code: false, spoiler: null };
  const pieces = cutSpan(span, base);
  assert.deepEqual(pieces.map((piece) => piece.text), ['a ', '@Ana', ' b']);
  assert.deepEqual(pieces.map((piece) => piece.mention?.user), [undefined, 'ana', undefined]);
  assert.deepEqual(cutSpan({ ...span, code: true }, base), [{ text: base.text, link: undefined, mention: undefined }]);
  const offset = cutSpan({ ...span, text: 'na b', start: 4 }, base);
  assert.deepEqual(offset.map((piece) => [piece.text, piece.mention?.user]), [['na', 'ana'], [' b', undefined]]);
});

test('a look carries text, blocks, jumbo and stamps', () => {
  const looks = createLooks(tools);
  const look = looks.lookOf(message('1', '**oi** <@ana>'), 'hoje', nameOf);
  assert.equal(look.text, '**oi** @Ana');
  assert.equal(look.blocks.length, 1);
  assert.equal(look.jumbo, false);
  assert.equal(look.clock, '08:03');
  assert.equal(look.date, '10 de junho de 2026');
  assert.equal(looks.lookOf(message('2', '😀'), 'hoje', nameOf).jumbo, true);
  assert.equal(looks.lookOf(message('3', '😀', { gif: { url: 'u', width: 1, height: 1 } as LookSource['gif'] }), 'hoje', nameOf).jumbo, false);
});

test('looks are reused until what they depend on changes', () => {
  let parsed = 0;
  const counting: LookTools = { ...tools, parseMarkup: (text, guarded) => (parsed++, parseMarkup(text, guarded)) };
  const looks = createLooks(counting);
  const first = looks.lookOf(message('1', 'oi <@ana>'), 'hoje', nameOf);
  assert.equal(looks.lookOf(message('1', 'oi <@ana>'), 'hoje', nameOf), first);
  assert.equal(parsed, 1);
  assert.notEqual(looks.lookOf(message('1', 'oi <@ana>!'), 'hoje', nameOf), first);
  assert.notEqual(looks.lookOf(message('1', 'oi <@ana>!', { edited_at: 5 }), 'hoje', nameOf).text, first.text);
  const edited = looks.lookOf(message('1', 'oi <@ana>!', { edited_at: 5 }), 'hoje', nameOf);
  assert.notEqual(looks.lookOf(message('1', 'oi <@ana>!', { edited_at: 5 }), 'amanhã', nameOf), edited);
  const renamed = looks.lookOf(message('1', 'oi <@ana>!', { edited_at: 5 }), 'amanhã', (user) => (user === 'ana' ? 'Aninha' : null));
  assert.equal(renamed.text, 'oi @Aninha!');
  assert.equal(parsed, 5);
});

test('old looks are pruned once far more are kept than shown', () => {
  const looks = createLooks(tools);
  for (let i = 0; i < 305; i++) looks.lookOf(message(`m${i}`, 'oi'), 'hoje', nameOf);
  const kept = new Map([['m0', true], ['m1', true], ['m2', true], ['m3', true], ['m4', true]]);
  looks.prune(kept);
  assert.equal(looks.size(), 305);
  looks.lookOf(message('m305', 'oi'), 'hoje', nameOf);
  looks.prune(kept);
  assert.equal(looks.size(), 5);
});
