import assert from 'node:assert/strict';
import { test } from 'node:test';
import { friendly } from '../src/lib/app/friendly.ts';

test('server errors lose their status and gain a capital and a period', () => {
  assert.equal(friendly('grupo não encontrado (HTTP 404)'), 'Grupo não encontrado.');
  assert.equal(friendly('  nome em uso  '), 'Nome em uso.');
  assert.equal(friendly('a (HTTP 400) b (HTTP 500)'), 'A (HTTP 400) b.');
});

test('network failures read as no connection', () => {
  for (const error of ['https://exemplo.com/api failed', 'error sending request: connection refused', 'dns error', 'operation timed out', 'timeout', 'Network unreachable']) {
    assert.equal(friendly(error), 'Sem conexão com o servidor.');
  }
});

test('an empty error still says something', () => {
  assert.equal(friendly(''), 'Algo deu errado.');
  assert.equal(friendly(' (HTTP 500)'), 'Algo deu errado.');
});
