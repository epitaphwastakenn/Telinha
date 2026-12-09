import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isAddress, readInvite } from '../src/lib/server.ts';

test('recognizes a community address', () => {
  assert.equal(isAddress('suacomunidade.workers.dev'), true);
  assert.equal(isAddress(' https://suacomunidade.workers.dev '), true);
  assert.equal(isAddress('https://suacomunidade.workers.dev/i/AbC'), true);
  assert.equal(isAddress('localhost:8787'), true);
  assert.equal(isAddress('http://127.0.0.1:8787'), true);
  assert.equal(isAddress('suacomunidade'), false);
  assert.equal(isAddress('AbC_12-x'), false);
  assert.equal(isAddress('duas palavras.com'), false);
  assert.equal(isAddress('   '), false);
});

test('reads an invite link', () => {
  assert.deepEqual(readInvite('https://Minha.workers.dev/i/AbC_12-x'), { host: 'minha.workers.dev', code: 'AbC_12-x' });
  assert.deepEqual(readInvite('AbC'), { host: null, code: 'AbC' });
});
