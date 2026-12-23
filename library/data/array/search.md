# data/array/search

Immutable array comparison, indexed lookups, binary search and sortedness with explicit callback policies.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/array/search</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/array/search/source/">View source</a><a href="/packages/search/?q=%2Bdata/array/search">Search module</a><a href="/reference-sources/data/array/search.cinch" download="search.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/array](../array.md), [data/bool](../bool.md), [data/bytes](../bytes.md), [data/compare](../compare.md), [data/list](../list.md), [data/machine](../machine.md), [data/nat](../nat.md), [data/option](../option.md), [data/ordering](../ordering.md), [data/search](../search.md), [data/wide](../wide.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Comparison, binary search, Eytzinger static search indices, and 16-way cache-line S-Trees.
Linear searches stop at the first match. Binary, Eytzinger, and S-Tree searches return
the first equivalent element or its insertion position (lower bound). Static search indices
construct their contiguous byte layouts strictly through `%1`-linear ownership.

</details>

<details class="doc-synopsis"><summary>Synopsis (22 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-EytzingerIndex">EytzingerIndex</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">EytzingerIndex</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#t-STreeI64">STreeI64</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">STreeI64</strong></code></li><li><a class="syn-name" href="#v-binary-search">binary-search</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">binary-search</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code></li><li><a class="syn-name" href="#v-binary-search-by">binary-search-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">binary-search-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code></li><li><a class="syn-name" href="#v-compare">compare</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">compare</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code></li><li><a class="syn-name" href="#v-compare-by">compare-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">compare-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code></li><li><a class="syn-name" href="#v-contains">contains</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">contains</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-contains-by">contains-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">contains-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-equal">equal</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">equal</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-equal-by">equal-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">equal-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-eytzinger-from-sorted">eytzinger-from-sorted</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">eytzinger-from-sorted</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-eytzinger-lower-bound-by">eytzinger-lower-bound-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">eytzinger-lower-bound-by</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-eytzinger-search">eytzinger-search</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">eytzinger-search</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code></li><li><a class="syn-name" href="#v-eytzinger-search-by">eytzinger-search-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">eytzinger-search-by</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code></li><li><a class="syn-name" href="#v-index">index</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">index</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-index-by">index-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">index-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-is-sorted">is-sorted</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-sorted</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-is-sorted-by">is-sorted-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-sorted-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-stree-i64-contains">stree-i64-contains</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">stree-i64-contains</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-stree-i64-from-sorted">stree-i64-from-sorted</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">stree-i64-from-sorted</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a></code></li><li><a class="syn-name" href="#v-stree-i64-length">stree-i64-length</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">stree-i64-length</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-stree-i64-lower-bound">stree-i64-lower-bound</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">stree-i64-lower-bound</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-EytzingerIndex">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">EytzingerIndex</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-EytzingerIndex" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L195" title="View source at line 195">Source</a></span></div>
<div class="doc-body">

Static cache-friendly 1-indexed BFS (Eytzinger) search index over sorted elements.
Top tree levels remain L1-resident; lower-bound queries run branchlessly and recover
exact original sorted indices via trailing-ones extraction.

</div>
</article>

<article class="doc-entry" id="t-STreeI64">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">STreeI64</strong></code><span class="doc-sig-links"><a href="#t-STreeI64" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L290" title="View source at line 290">Source</a></span></div>
<div class="doc-body">

Cache-line-aligned 16-way static B+ search tree (S-Tree) for sorted `I64` keys.
Each node packs 16 sorted `I64` keys into one 128-byte block inside a single contiguous
`Bytes` buffer built linearly (`%1`). Lower-bound queries descend root-to-leaf in
`ceil(log_16(N))` branchless 16-key block scans with no index indirection table.

</div>
</article>

# Values

<article class="doc-entry" id="v-binary-search">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">binary-search</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code><span class="doc-sig-links"><a href="#v-binary-search" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L113" title="View source at line 113">Source</a></span></div>
<div class="doc-body">

Find the first equivalent value or its insertion position using Compare.

</div>
</article>

<article class="doc-entry" id="v-binary-search-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">binary-search-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code><span class="doc-sig-links"><a href="#v-binary-search-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L95" title="View source at line 95">Source</a></span></div>
<div class="doc-body">

Find a key in ascending order. The callback compares an array element
with the key, allowing a different key type. Duplicate keys return the first index.

</div>
</article>

<article class="doc-entry" id="v-compare">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">compare</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code><span class="doc-sig-links"><a href="#v-compare" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L90" title="View source at line 90">Source</a></span></div>
<div class="doc-body">

Lexicographic comparison using the element Compare instance.

</div>
</article>

<article class="doc-entry" id="v-compare-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">compare-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code><span class="doc-sig-links"><a href="#v-compare-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L70" title="View source at line 70">Source</a></span></div>
<div class="doc-body">

Lexicographically compare arrays, putting a proper prefix before the longer array.

</div>
</article>

<article class="doc-entry" id="v-contains">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">contains</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-contains" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L47" title="View source at line 47">Source</a></span></div>
<div class="doc-body">

Whether an element equals the requested value.

</div>
</article>

<article class="doc-entry" id="v-contains-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">contains-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-contains-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L43" title="View source at line 43">Source</a></span></div>
<div class="doc-body">

Whether an element satisfies the predicate.

</div>
</article>

<article class="doc-entry" id="v-equal">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">equal</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-equal" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L66" title="View source at line 66">Source</a></span></div>
<div class="doc-body">

Compare corresponding elements using their equality instance.

</div>
</article>

<article class="doc-entry" id="v-equal-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">equal-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-equal-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L52" title="View source at line 52">Source</a></span></div>
<div class="doc-body">

Compare lengths before calling the element equality predicate. An unequal
pair ends comparison immediately. The two element types may differ.

</div>
</article>

<article class="doc-entry" id="v-eytzinger-from-sorted">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">eytzinger-from-sorted</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-eytzinger-from-sorted" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L208" title="View source at line 208">Source</a></span></div>
<div class="doc-body">

Build an Eytzinger BFS search index from a sorted array in O(n) time and O(log n) stack.

</div>
</article>

<article class="doc-entry" id="v-eytzinger-lower-bound-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">eytzinger-lower-bound-by</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-eytzinger-lower-bound-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L259" title="View source at line 259">Source</a></span></div>
<div class="doc-body">

Return the lower-bound index (first element >= key, or length) in original sorted order.

</div>
</article>

<article class="doc-entry" id="v-eytzinger-search">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">eytzinger-search</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code><span class="doc-sig-links"><a href="#v-eytzinger-search" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L279" title="View source at line 279">Source</a></span></div>
<div class="doc-body">

Search an Eytzinger index using the element Compare instance.

</div>
</article>

<article class="doc-entry" id="v-eytzinger-search-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">eytzinger-search-by</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-EytzingerIndex" title="data/array/search.EytzingerIndex">EytzingerIndex</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code><span class="doc-sig-links"><a href="#v-eytzinger-search-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L267" title="View source at line 267">Source</a></span></div>
<div class="doc-body">

Search an Eytzinger index returning `(index, found)` matching `array-binary-search-by`.

</div>
</article>

<article class="doc-entry" id="v-index">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">index</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-index" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L39" title="View source at line 39">Source</a></span></div>
<div class="doc-body">

Locate the first element equal to the requested value.

</div>
</article>

<article class="doc-entry" id="v-index-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">index-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-index-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L26" title="View source at line 26">Source</a></span></div>
<div class="doc-body">

Locate the first element satisfying a predicate, visiting elements in order.

</div>
</article>

<article class="doc-entry" id="v-is-sorted">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-sorted</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ordered</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/compare/#c-Compare" title="data/compare.Compare">Compare</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-sorted" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L134" title="View source at line 134">Source</a></span></div>
<div class="doc-body">

Test nondecreasing order using Compare, including its floating NaN policy.

</div>
</article>

<article class="doc-entry" id="v-is-sorted-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-sorted-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-sorted-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L117" title="View source at line 117">Source</a></span></div>
<div class="doc-body">

Test whether the array is in nondecreasing order, stopping at the first inversion.

</div>
</article>

<article class="doc-entry" id="v-stree-i64-contains">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">stree-i64-contains</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-stree-i64-contains" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L496" title="View source at line 496">Source</a></span></div>
<div class="doc-body">

Test whether `key` is present in an `STreeI64`.

</div>
</article>

<article class="doc-entry" id="v-stree-i64-from-sorted">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">stree-i64-from-sorted</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a></code><span class="doc-sig-links"><a href="#v-stree-i64-from-sorted" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L304" title="View source at line 304">Source</a></span></div>
<div class="doc-body">

Build a 16-way cache-line S-Tree from a sorted `Array I64` using `%1`-linear buffer fills.

</div>
</article>

<article class="doc-entry" id="v-stree-i64-length">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">stree-i64-length</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-stree-i64-length" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L295" title="View source at line 295">Source</a></span></div>
<div class="doc-body">

Number of elements stored in an `STreeI64`.

</div>
</article>

<article class="doc-entry" id="v-stree-i64-lower-bound">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">stree-i64-lower-bound</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/search/#t-STreeI64" title="data/array/search.STreeI64">STreeI64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-stree-i64-lower-bound" title="Permalink">#</a><a href="/packages/stdlib/data/array/search/source/#L491" title="View source at line 491">Source</a></span></div>
<div class="doc-body">

Return the lower-bound index (first index with value >= key, or length) in an `STreeI64`.

</div>
</article>
