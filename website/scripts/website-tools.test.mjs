import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { DIST, asciiJson, sourceJson, parsePage, resolveLocal } from './website-tools.mjs';
import { pretty_scheme, scheme_to_html, extract_instance_heads, format_type_params } from './cinch-type-format.mjs';
import { readDocs } from './library-docs.mjs';
import { anchor, summarize, resolve_symbol_links, render_entry_block } from './generate-library-reference.mjs';

test('canonical type schemes preserve binders, kinds, effects, multiplicity and links', () => {
  const scheme = 'forall (r: Region) (a: Type). (d: relation/eq.Eq a, s: algebra/semigroup.Semigroup a) => (effect/clock.Duration -> (([Mut r, ..e] a) %1 -> [IO, Throw text/tar.Error] (data/core.List a)))';
  assert.equal(pretty_scheme(scheme), 'forall (r: Region) a. (d: Eq a, s: Semigroup a) => Duration -> ([Mut r, ..e] a) %1 -> [IO, Throw Error] List a');
  const html = scheme_to_html(scheme, { 'effect/clock.Duration': '/duration/', IO: '/io/' });
  assert(html.includes('href="/duration/" title="effect/clock.Duration">Duration</a>'));
  assert(html.includes('href="/io/" title="IO">IO</a>'));
  assert(html.includes('<span class="tok-keyword">%1</span>'));
  assert.equal(pretty_scheme('(arg1 < (data/bytes.len arg0)) => ((arg0: Bytes) -> ((arg1: Nat) -> { r: Nat | (0 <= r && r <= 255) }))'), '(arg1 < len arg0) => (arg0: Bytes) -> (arg1: Nat) -> { r: Nat | 0 <= r && r <= 255 }');
  assert.equal(pretty_scheme('((x: a) -> (data/list.append @(a) (data/core.Cons @(a) x ys)) == ys)'), '(x: a) -> append @(a) (Cons @(a) x ys) == ys');
  assert.equal(pretty_scheme('((a -> b) -> (data/core.List (data/core.Option a)))'), '(a -> b) -> List (Option a)');
  assert.deepEqual(extract_instance_heads('category/functor.Functor (data/core.Result e)'), ['category/functor.Functor', 'data/core.Result']);
  assert.deepEqual(extract_instance_heads('bad syntax =>'), [null, null]);
  assert.deepEqual(format_type_params([{ name: 'a', kind: 'Type' }, { name: 'f', kind: 'Type -> Type' }])[0], 'a (f: Type -> Type)');
  assert(scheme_to_html('a => <&', {}).includes('&lt;'));
});

test('documentation comments attach to the declaration they touch', () => {
  const { module, declarations, diagnostics } = readDocs([
    '-- | The module.', '', 'import data/list', '',
    '-- | A shape.', '#[derive(Eq)]', 'data Shape', '  -- | A circle.', '  | Circle: Nat -> Shape', '  | Dot: Shape', '',
    'signature Area a', '  -- | Its area.', '  area: a -> Nat', '',
    '-- A detached comment.', '', '-- Joins two shapes.', '#[inline(always)] #[no-alloc] (<+>): Shape -> Shape -> Shape', '(<+>) a b = a', '',
    'plain: Nat', 'plain = 1', '-- ^ After it.', '', 'instance Area_Shape: Area Shape', '  area s = 0', '', '-- | Lost.',
  ].join('\n'));
  const at = (key) => { const { line, doc } = declarations.get(key); return [line, doc?.markdown ?? null]; };
  assert.equal(module.markdown, 'The module.');
  assert.deepEqual(at('type:Shape'), [7, 'A shape.']);
  assert.deepEqual(at('member:Shape.Circle'), [9, 'A circle.']);
  assert.deepEqual(at('member:Shape.Dot'), [10, null]);
  assert.deepEqual(at('type:Area'), [12, null]);
  assert.deepEqual(at('member:Area.area'), [14, 'Its area.']);
  assert.deepEqual(at('value:<+>'), [19, 'Joins two shapes.']);
  assert.deepEqual(at('value:plain'), [22, 'After it.']);
  assert.deepEqual(at('instance:Area_Shape'), [26, null]);
  assert.deepEqual(diagnostics.map(({ code, line }) => [code, line]), [['orphan-doc', 29]]);
});

test('generator anchors, source links and symbol comments retain their contracts', () => {
  assert.equal(anchor('value', '++'), 'v-op-2b2b');
  assert.equal(anchor('method', 'Eq-=='), 'm-Eq-op-3d3d');
  assert.equal(anchor('value', 'a.b'), 'v-a_2e_b');
  assert.equal(summarize('Read [`values`](symbol:data/array.values). More text.'), 'Read values.');
  assert.equal(resolve_symbol_links('[known](symbol:X) [unknown](symbol:Y)', { X: '/x/' }), '[known](/x/) unknown');
  const block = render_entry_block('v-x', '<b>x</b>', 'Prose.', 'data/x', 12, '<details>extra</details>');
  assert(block.includes('href="/packages/stdlib/data/x/source/#L12" title="View source at line 12"'));
  assert(block.includes('\n\nProse.\n\n<details>extra</details>\n'));
});

test('JSON retains recorded Python-compatible source hash inputs', () => {
  assert.equal(sourceJson({ 'β.cinch': '𝄞\n', 'A.cinch': '"' }), '{"A.cinch": "\\\"", "\\u03b2.cinch": "\\ud834\\udd1e\\n"}');
  assert.equal(asciiJson({ message: 'é →' }), '{"message":"\\u00e9 \\u2192"}');
});

test('HTML audits inspect real tags, decode references and ignore raw script markup', () => {
  const directory = mkdtempSync(path.join(os.tmpdir(), 'cinch-website-html-'));
  try {
    const file = path.join(directory, 'index.html');
    writeFileSync(file, '<!doctype html><!-- <a id="fake" href="/fake/"> -->' +
      '<h1 ID="a&amp;b">Caf&eacute; &NotEqualTilde;</h1><a href="../next/?x=1&amp;y=2#caf%C3%A9">next</a>' +
      '<script>const source = \'<a id="fake-script" href="/fake-script/">\';</script>' +
      '<style>.x::after{content:"<a id=wrong>"}</style><p id=a&amp;b>duplicate</p><br id=last />');
    const parsed = parsePage(file);
    assert.deepEqual([...parsed.ids], ['a&b', 'last']);
    assert.deepEqual(parsed.duplicates, ['a&b']);
    assert.deepEqual(parsed.links, ['../next/?x=1&y=2#caf%C3%A9']);
    assert(parsed.text.join('').includes('Café ≂̸'));
    const local = resolveLocal(path.join(DIST, 'packages/stdlib/data/x/index.html'), '../y/#a%26b');
    assert.equal(local.target, path.join(DIST, 'packages/stdlib/data/y/index.html'));
    assert.equal(local.fragment, 'a&b');
    assert.equal(resolveLocal(file, 'https://example.com/'), null);
    assert.equal(resolveLocal(file, '//example.com/'), null);
  } finally { rmSync(directory, { recursive: true, force: true }); }
});
