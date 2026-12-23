import assert from 'node:assert/strict';
import { parseTypeExpr, runHoogleSearch, type CompactSearchEntry } from '../src/lib/hoogle-search.ts';

const sample: CompactSearchEntry[] = [
  {
    m: 'data/list',
    n: 'map',
    k: 'v',
    s: 'map: forall a b. (a -> b) -> List a -> List b',
    d: 'Apply a function to every element of a list.',
    h: 'v-map',
    l: 54,
  },
  {
    m: 'data/result',
    n: 'to-option',
    k: 'v',
    s: 'to-option: forall e a. Result e a -> Option a',
    d: 'The value as an option, the error dropped.',
    h: 'v-to-option',
    l: 116,
  },
  {
    m: 'data/result',
    n: 'from-option',
    k: 'v',
    s: 'from-option: forall e a. e -> Option a -> Result e a',
    d: 'The option as a result, with the error supplied for None.',
    h: 'v-from-option',
    l: 123,
  },
  {
    m: 'data/list',
    n: 'sort',
    k: 'v',
    s: 'sort: forall a. (ord: Ord a) => List a -> List a',
    d: 'Sort a list in ascending order.',
    h: 'v-sort',
    l: 201,
  },
  {
    m: 'function/combinators',
    n: 'id',
    k: 'v',
    s: 'id: forall a. a -> a',
    d: 'The identity function.',
    h: 'v-id',
    l: 12,
  },
  {
    m: 'crypto/aes',
    n: 'encrypt',
    k: 'v',
    s: 'encrypt: Bytes -> Bytes -> Result AesError Bytes',
    d: 'Encrypt a block with AES.',
    h: 'v-encrypt',
    l: 88,
  },
  {
    m: 'category/functor',
    n: 'Functor',
    k: 'c',
    s: 'signature Functor f',
    d: 'Types that can be mapped over.',
    h: 'c-Functor',
    l: 10,
  },
];

assert.ok(parseTypeExpr('(a -> b) -> List a -> List b'));
assert.ok(parseTypeExpr('forall (r: Region) a. (d: Eq a) => STM a -> [Cancel r, STM] Option a'));

// 1. Alpha-renamed type signature query
const mapHits = runHoogleSearch(sample, '(x -> y) -> List x -> List y');
assert.equal(mapHits[0]?.entry.n, 'map');

// 2. Argument-reordered type query
const reordered = runHoogleSearch(sample, 'List a -> (a -> b) -> List b');
assert.equal(reordered[0]?.entry.n, 'map');

// 3. Result -> Option query
const resOpt = runHoogleSearch(sample, 'Result e a -> Option a');
assert.equal(resOpt[0]?.entry.n, 'to-option');

// 4. Polymorphic subsumption: Int -> Int finds id: a -> a
const poly = runHoogleSearch(sample, 'Int -> Int');
assert.ok(poly.some((h) => h.entry.n === 'id'));

// 5. Constrained query
const ordHits = runHoogleSearch(sample, 'Ord a => List a -> List a');
assert.equal(ordHits[0]?.entry.n, 'sort');

// 6. Module include/exclude & kind filters
const scoped = runHoogleSearch(sample, '+data/result option');
assert.equal(scoped.length, 2);
assert.ok(scoped.every((h) => h.entry.m === 'data/result'));

const excluded = runHoogleSearch(sample, '-crypto Bytes -> Result');
assert.ok(excluded.every((h) => !h.entry.m.startsWith('crypto/')));

const classes = runHoogleSearch(sample, 'is:class');
assert.equal(classes.length, 1);
assert.equal(classes[0]?.entry.n, 'Functor');

const cryptoScoped = runHoogleSearch(sample, '+crypto Bytes');
assert.equal(cryptoScoped.length, 1);
assert.equal(cryptoScoped[0]?.entry.m, 'crypto/aes');

// 7. Combined name: type query
const combined = runHoogleSearch(sample, 'map: (a -> b) -> List a -> List b');
assert.equal(combined.length, 1);
assert.equal(combined[0]?.entry.n, 'map');

// 8. Refinements, effects and preconditions compare by their types
assert.deepEqual(parseTypeExpr('(i < len b) => (b: Bytes) -> { r: Nat | r > 0 }')?.tag, 'qual');
assert.equal(runHoogleSearch(sample, 'List a -> [IO] List a')[0]?.entry.n, 'sort');

console.log('Hoogle search tests passed');
