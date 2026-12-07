import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseMarkup, plainPreview, type Block, type Span } from '../src/lib/markup.ts';

const spans = (block: Block): Span[] => (block.kind === 'code' ? [] : block.spans);
const only = (text: string, guarded = []) => spans(parseMarkup(text, guarded)[0]);
const texts = (list: Span[]) => list.map((s) => s.text);

test('plain text stays one span', () => {
  assert.deepEqual(texts(only('oi tudo bem?')), ['oi tudo bem?']);
  assert.deepEqual(parseMarkup(''), []);
});

test('bold, italic, underline, strike', () => {
  const list = only('a **b** *c* __d__ ~~e~~ _f_');
  assert.ok(list.find((s) => s.text === 'b')!.bold);
  assert.ok(list.find((s) => s.text === 'c')!.italic);
  assert.ok(list.find((s) => s.text === 'd')!.underline);
  assert.ok(list.find((s) => s.text === 'e')!.strike);
  assert.ok(list.find((s) => s.text === 'f')!.italic);
});

test('nested styles', () => {
  const [span] = only('***x***');
  assert.equal(span.text, 'x');
  assert.ok(span.bold && span.italic);
  const list = only('**a *b* c**');
  assert.deepEqual(texts(list), ['a ', 'b', ' c']);
  assert.ok(list[1].bold && list[1].italic);
});

test('casual text is left alone', () => {
  for (const text of ['2*3*4', 'snake_case_name', 'a * b * c', '*correção', 'custa 5_000_000', 'x**', '** a **', 'a|b||c', '`', '``']) {
    assert.equal(texts(only(text)).join(''), text, text);
    assert.ok(only(text).every((s) => !s.bold && !s.italic && !s.code && s.spoiler == null), text);
  }
});

test('escapes', () => {
  assert.equal(texts(only('\\*\\*a\\*\\*')).join(''), '**a**');
  assert.ok(only('\\*\\*a\\*\\*').every((s) => !s.bold));
});

test('inline code ignores markup', () => {
  const list = only('use `**a**` aqui');
  assert.deepEqual(texts(list), ['use ', '**a**', ' aqui']);
  assert.ok(list[1].code && !list[1].bold);
  assert.equal(list[2].start, 'use `**a**`'.length);
});

test('spoilers are numbered', () => {
  const list = only('||a|| b ||c||');
  assert.equal(list[0].spoiler, 0);
  assert.equal(list[2].spoiler, 1);
});

test('guarded ranges keep their markers', () => {
  const url = 'https://a.com/__x__/*y*';
  const text = `veja ${url} **ok**`;
  const list = only(text, [{ start: 5, end: 5 + url.length }]);
  assert.ok(texts(list).join('').includes(url));
  assert.ok(list.find((s) => s.text === 'ok')!.bold);
});

test('span starts point at the source text', () => {
  const text = 'a **bb** c';
  for (const span of only(text)) assert.equal(text.slice(span.start, span.start + span.text.length), span.text);
});

test('code blocks', () => {
  const [first, block, last] = parseMarkup('antes\n```rust\nfn main() {}\n```\ndepois');
  assert.equal(first.kind, 'text');
  assert.deepEqual(block, { kind: 'code', lang: 'rust', text: 'fn main() {}' });
  assert.deepEqual(texts(spans(last)), ['depois']);
  assert.deepEqual(parseMarkup('```abc```'), [{ kind: 'code', lang: '', text: 'abc' }]);
  assert.equal(parseMarkup('```sem fim')[0].kind, 'text');
});

test('quotes, headings and bullets', () => {
  const blocks = parseMarkup('> um\n> dois\n# Título\n## Sub\n- item\n* outro\nfim');
  assert.deepEqual(blocks.map((b) => b.kind), ['quote', 'heading', 'heading', 'bullet', 'bullet', 'text']);
  assert.equal(texts(spans(blocks[0])).join(''), 'um\ndois');
  assert.equal(blocks[1].kind === 'heading' && blocks[1].level, 1);
  assert.equal(parseMarkup('#hashtag')[0].kind, 'text');
  assert.equal(parseMarkup('-sem espaço')[0].kind, 'text');
});

test('multi-line text stays in one block', () => {
  const blocks = parseMarkup('um\n\n**dois**\ntrês');
  assert.equal(blocks.length, 1);
  assert.equal(texts(spans(blocks[0])).join(''), 'um\n\ndois\ntrês');
});

test('previews hide spoilers and drop markers', () => {
  assert.equal(plainPreview('o **fim** é ||ele morre||!'), 'o fim é ▒▒▒▒!');
  assert.equal(plainPreview('```\ncódigo\n```'), 'código');
  assert.equal(plainPreview('nada de mais'), 'nada de mais');
});
