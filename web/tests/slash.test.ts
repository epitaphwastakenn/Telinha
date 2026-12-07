import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseMarkup, plainPreview } from '../src/lib/markup.ts';
import { matchingSlash, runSlash, typedSlash } from '../src/lib/slash.ts';

test('typed commands', () => {
  assert.equal(typedSlash('/sh'), 'sh');
  assert.equal(typedSlash('/shrug oi'), null);
  assert.equal(typedSlash('oi /sh'), null);
  assert.deepEqual(matchingSlash('s').map((c) => c.name), ['spoiler', 'shrug', 'silenciar']);
  assert.deepEqual(matchingSlash('shrug'), []);
});

test('text commands', () => {
  assert.deepEqual(runSlash('/spoiler o fim'), { kind: 'send', text: '||o fim||' });
  assert.equal(runSlash('/spoiler'), null);
  assert.deepEqual(runSlash('/gif gato bravo'), { kind: 'gif', query: 'gato bravo' });
  assert.deepEqual(runSlash('/nperturbe'), { kind: 'dnd' });
  assert.deepEqual(runSlash('/silenciar'), { kind: 'mute' });
});

test('ordinary text is not a command', () => {
  assert.equal(runSlash('oi'), null);
  assert.equal(runSlash('/desconhecido'), null);
  assert.equal(runSlash('/usr/bin/env'), null);
  assert.equal(runSlash('https://a.com'), null);
});

test('faces survive the formatter', () => {
  const shrug = runSlash('/shrug');
  assert.ok(shrug?.kind === 'send');
  assert.equal(plainPreview(shrug.text), '¯\\_(ツ)_/¯');
  const unflip = runSlash('/unflip calma');
  assert.ok(unflip?.kind === 'send');
  assert.equal(plainPreview(unflip.text), 'calma ┬─┬ノ( º _ ºノ)');
  assert.equal(parseMarkup('(╯°□°)╯︵ ┻━┻')[0].kind, 'text');
});
