import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chosenIndex, replaceBefore, stepChosen, toggleWrap, wrapMarkers } from '../src/lib/chat/composer.ts';
import { jumpLabel, limitNote, reactionLine, storedLabel, typingLine } from '../src/lib/chat/labels.ts';

test('wrapping a selection toggles its markers', () => {
  assert.deepEqual(toggleWrap('um dois', 3, 7, wrapMarkers.b), { draft: 'um **dois**', start: 5, end: 9 });
  assert.deepEqual(toggleWrap('um **dois**', 5, 9, '**'), { draft: 'um dois', start: 3, end: 7 });
  assert.deepEqual(toggleWrap('oi', 2, 2, wrapMarkers.e), { draft: 'oi``', start: 3, end: 3 });
  assert.deepEqual(toggleWrap('oi', 0, 2, wrapMarkers.i), { draft: '*oi*', start: 1, end: 3 });
});

test('text replaces what was typed before the caret', () => {
  assert.deepEqual(replaceBefore('oi @an tudo', 6, 3, '@Ana '), { draft: 'oi @Ana  tudo', at: 8 });
  assert.deepEqual(replaceBefore('', 0, 0, '/gif '), { draft: '/gif ', at: 5 });
  assert.deepEqual(replaceBefore('ab', 9, 5, 'x'), { draft: 'x', at: 1 });
});

test('the chosen suggestion stays in range and wraps', () => {
  assert.equal(chosenIndex(5, 3), 2);
  assert.equal(chosenIndex(1, 3), 1);
  assert.equal(chosenIndex(4, 0), 0);
  assert.equal(stepChosen(0, 3, -1), 2);
  assert.equal(stepChosen(2, 3, 1), 0);
  assert.equal(stepChosen(1, 3, 1), 2);
});

test('who reacted', () => {
  assert.equal(reactionLine([], '👍'), '');
  assert.equal(reactionLine(['Ana'], '👍'), 'Ana reagiu com 👍');
  assert.equal(reactionLine(['Ana', 'Bia', 'Caio'], '👍'), 'Ana, Bia e Caio reagiram com 👍');
  assert.equal(reactionLine(['a', 'b', 'c', 'd', 'e'], '👍'), '5 pessoas reagiram com 👍');
});

test('who is typing', () => {
  assert.equal(typingLine([]), null);
  assert.equal(typingLine(['Ana']), 'Ana está digitando…');
  assert.equal(typingLine(['Ana', 'Bia']), 'Ana e Bia estão digitando…');
  assert.equal(typingLine(['Ana', 'Bia', 'Caio']), 'Ana, Bia e Caio estão digitando…');
  assert.equal(typingLine(['a', 'b', 'c', 'd']), 'Várias pessoas estão digitando…');
});

test('message limit notes', () => {
  assert.deepEqual(limitNote(10, 1000, false, 1, 2), { warning: null, color: 2 });
  assert.deepEqual(limitNote(900, 1000, true, 1, 2), { warning: 'Perto do limite', color: 0xf5b942 });
  assert.deepEqual(limitNote(1000, 1000, true, 1, 2), { warning: 'Limite: as antigas se apagam', color: 1 });
  assert.equal(limitNote(1000, 1000, false, 1, 2).warning, 'Limite atingido: cada mensagem nova apaga a mais antiga');
  assert.equal(limitNote(450, 500, false, 1, 2).warning, null);
  assert.equal(limitNote(500, 500, false, 1, 2).color, 1);
  assert.equal(storedLabel(1200, 1000), '1000/1000');
  assert.equal(storedLabel(12, 1000), '12/1000');
});

test('jump bar label', () => {
  assert.equal(jumpLabel(0), 'Você está vendo mensagens antigas');
  assert.equal(jumpLabel(1), '1 mensagem nova');
  assert.equal(jumpLabel(4), '4 mensagens novas');
});
