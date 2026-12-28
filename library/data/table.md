# data/table

Phantom-moded relational tables (`Table Open a` and `Table Closed a`) with `.rodata` static row arrays and `XIDT` open-addressed CSR hash-index probes.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/table</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/table/source/">View source</a><a href="/packages/search/?q=%2Bdata/table">Search module</a><a href="/reference-sources/data/table.cinch" download="table.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/arithmetic](../algebra/arithmetic.md), [category/foldable](../category/foldable.md), [data/array](array.md), [data/bool](bool.md), [data/bytes](bytes.md), [data/char](char.md), [data/core](core.md), [data/int](int.md), [data/list](list.md), [data/machine](machine.md), [data/nat](nat.md), [data/set](set.md), [data/string](string.md), [data/symbol](symbol.md), [relation/eq](../relation/eq.md), [relation/ord](../relation/ord.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Table: phantom-moded relational tables (`Table Open a`, `Table Closed a`)
with zero-allocation `.rodata` CSR open-addressed hash-index probes (`XIDT`).

Putting `mode` first gives `Table mode : Type -> Type`, so `Foldable (Table mode)`
covers both `Table Open a` (compile-time extensible via `meta insert`) and
`Table Closed a` (sealed runtime, reflection, and JSON snapshot tables).

</details>

<details class="doc-synopsis"><summary>Synopsis (31 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Closed">Closed</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Closed</strong></code></li><li><a class="syn-name" href="#t-Open">Open</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Open</strong></code></li><li><a class="syn-name" href="#t-Table">Table</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Table</strong> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-build-csr-index">build-csr-index</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">build-csr-index</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-close">close</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">close</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">f</span>: <span class="tok-constructor">Type</span> <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Type</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">ff</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/category/foldable/#c-Foldable" title="category/foldable.Foldable">Foldable</a> <span class="tok-variable">f</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">f</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-csr-hash-bool">csr-hash-bool</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-bool</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-bytes">csr-hash-bytes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-char">csr-hash-char</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-char</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-i64">csr-hash-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-int">csr-hash-int</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-int</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-nat">csr-hash-nat</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-nat</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-string">csr-hash-string</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-string</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-symbol">csr-hash-symbol</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-symbol</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/symbol/" title="Symbol">Symbol</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-hash-u64">csr-hash-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-hash-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-csr-magic">csr-magic</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">csr-magic</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-from-json">from-json</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-json</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-from-list">from-list</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-list</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ea</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-from-rodata">from-rodata</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-rodata</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-has-csr-index">has-csr-index</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">has-csr-index</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-index-by">index-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">index-by</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-is-empty">is-empty</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-member">member</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">member</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ea</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-open">open</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">open</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Open" title="data/table.Open">Open</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-open-keyed">open-keyed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">open-keyed</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">k</span>. (<span class="tok-variable">ek</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">k</span>) <span class="tok-operator">=&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Open" title="data/table.Open">Open</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-probe-csr">probe-csr</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">probe-csr</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-variable">k</span>. (<span class="tok-variable">ek</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">k</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-probe-csr-one">probe-csr-one</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">probe-csr-one</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-variable">k</span>. (<span class="tok-variable">ek</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">k</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-rows-list">rows-list</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">rows-list</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-size">size</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">size</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-to-array">to-array</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-array</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-to-list">to-list</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-list</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-to-set">to-set</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-set</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">oa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/ord/#c-Ord" title="relation/ord.Ord">Ord</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/set/#t-Set" title="data/set.Set">Set</a> <span class="tok-variable">a</span></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Closed">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Closed</strong></code><span class="doc-sig-links"><a href="#t-Closed" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L53" title="View source at line 53">Source</a></span></div>
<div class="doc-body">

Uninhabited phantom tag for sealed read-only tables.

</div>
</article>

<article class="doc-entry" id="t-Open">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Open</strong></code><span class="doc-sig-links"><a href="#t-Open" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L50" title="View source at line 50">Source</a></span></div>
<div class="doc-body">

Uninhabited phantom tag for compile-time extensible collector tables.

</div>
</article>

<article class="doc-entry" id="t-Table">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Table</strong> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-Table" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L58" title="View source at line 58">Source</a></span></div>
<div class="doc-body">

Contiguous row array paired with optional named `XIDT` CSR hash-index slabs.
For compile-time converged tables, both the row array and every CSR `Bytes`
slab live directly in `.rodata` as immortal (`rc == 0`) static constants.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-MkTable"><code><strong class="tok-constructor">MkTable</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code></li></ul></div>
<details class="doc-instances"><summary>Instances (3)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/query/#c-IntoQuery" title="data/query.IntoQuery">IntoQuery</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span>)</code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/query/#instances">data/query</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span>) <span class="tok-variable">a</span>)</code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/table/#instances">data/table</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/category/foldable/#c-Foldable" title="category/foldable.Foldable">Foldable</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span>)</code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/table/#instances">data/table</a></span></li></ul></details>
</div>
</article>

# Values

<article class="doc-entry" id="v-build-csr-index">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">build-csr-index</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-build-csr-index" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L447" title="View source at line 447">Source</a></span></div>
<div class="doc-body">

Build an `XIDT` open-addressed CSR hash-index slab over `rs` for `hash-fn`.

</div>
</article>

<article class="doc-entry" id="v-close">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">close</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">f</span>: <span class="tok-constructor">Type</span> <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Type</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">ff</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/category/foldable/#c-Foldable" title="category/foldable.Foldable">Foldable</a> <span class="tok-variable">f</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">f</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-close" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L72" title="View source at line 72">Source</a></span></div>
<div class="doc-body">

Seal any `Foldable` source (`Table Open a`, `Query a`, `List a`, `Option a`)
into a read-only `Table Closed a` view.

</div>
</article>

<article class="doc-entry" id="v-csr-hash-bool">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-bool</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-bool" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L201" title="View source at line 201">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-bytes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-bytes" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L159" title="View source at line 159">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-char">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-char</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-char" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L204" title="View source at line 204">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-i64" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L188" title="View source at line 188">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-int">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-int</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-int" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L191" title="View source at line 191">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-nat">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-nat</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-nat" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L196" title="View source at line 196">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-string">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-string</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-string" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L171" title="View source at line 171">Source</a></span></div>
<div class="doc-body">

Zero-copy, zero-allocation UTF-8 FNV-1a hash directly over `String`.

</div>
</article>

<article class="doc-entry" id="v-csr-hash-symbol">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-symbol</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/symbol/" title="Symbol">Symbol</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-symbol" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L207" title="View source at line 207">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-hash-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-hash-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-csr-hash-u64" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L185" title="View source at line 185">Source</a></span></div>
</article>

<article class="doc-entry" id="v-csr-magic">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">csr-magic</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-csr-magic" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L136" title="View source at line 136">Source</a></span></div>
</article>

<article class="doc-entry" id="v-from-json">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-json</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-from-json" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L80" title="View source at line 80">Source</a></span></div>
<div class="doc-body">

Compile-time JSON snapshot table (`Closed` so rules cannot mutate snapshot rows).

</div>
</article>

<article class="doc-entry" id="v-from-list">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-list</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ea</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-from-list" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L84" title="View source at line 84">Source</a></span></div>
<div class="doc-body">

Deduplicate `xs` preserving first-seen order into a `Table Closed a`.

</div>
</article>

<article class="doc-entry" id="v-from-rodata">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-rodata</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-from-rodata" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L76" title="View source at line 76">Source</a></span></div>
<div class="doc-body">

Construct a table directly from `.rodata` static row and CSR index slabs.

</div>
</article>

<article class="doc-entry" id="v-has-csr-index">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">has-csr-index</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-has-csr-index" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L252" title="View source at line 252">Source</a></span></div>
</article>

<article class="doc-entry" id="v-index-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">index-by</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-index-by" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L469" title="View source at line 469">Source</a></span></div>
<div class="doc-body">

Attach or replace the named CSR hash index on `tbl`.

</div>
</article>

<article class="doc-entry" id="v-is-empty">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-empty" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L123" title="View source at line 123">Source</a></span></div>
<div class="doc-body">

True when `tbl` holds zero rows.

</div>
</article>

<article class="doc-entry" id="v-member">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">member</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ea</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-member" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L128" title="View source at line 128">Source</a></span></div>
<div class="doc-body">

Membership check over `tbl`.

</div>
</article>

<article class="doc-entry" id="v-open">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">open</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Open" title="data/table.Open">Open</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-open" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L62" title="View source at line 62">Source</a></span></div>
<div class="doc-body">

Declare an open compile-time collector table (`meta insert` target).

</div>
</article>

<article class="doc-entry" id="v-open-keyed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">open-keyed</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">k</span>. (<span class="tok-variable">ek</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">k</span>) <span class="tok-operator">=&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Open" title="data/table.Open">Open</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-open-keyed" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L67" title="View source at line 67">Source</a></span></div>
<div class="doc-body">

Declare an open compile-time collector table enforcing uniqueness on `key-fn`.
Duplicate keys with unequal rows fail compilation with `E-META-CONFLICT`.

</div>
</article>

<article class="doc-entry" id="v-probe-csr">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">probe-csr</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-variable">k</span>. (<span class="tok-variable">ek</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">k</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-probe-csr" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L340" title="View source at line 340">Source</a></span></div>
<div class="doc-body">

Probe `tbl` for rows where `proj row == want` using the named `XIDT` CSR
hash index in O(1) when present (falling back to linear scan otherwise).

</div>
</article>

<article class="doc-entry" id="v-probe-csr-one">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">probe-csr-one</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-variable">k</span>. (<span class="tok-variable">ek</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">k</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">k</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-probe-csr-one" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L358" title="View source at line 358">Source</a></span></div>
<div class="doc-body">

Zero-list-allocation O(1) single-row lookup over `.rodata` or runtime CSR index.

</div>
</article>

<article class="doc-entry" id="v-rows-list">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">rows-list</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-rows-list" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L105" title="View source at line 105">Source</a></span></div>
<div class="doc-body">

Row list for any table mode (used by `Foldable` and `Query`).

</div>
</article>

<article class="doc-entry" id="v-size">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">size</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-size" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L118" title="View source at line 118">Source</a></span></div>
<div class="doc-body">

Cardinality of `tbl` in O(1).

</div>
</article>

<article class="doc-entry" id="v-to-array">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-array</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">mode</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-to-array" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L100" title="View source at line 100">Source</a></span></div>
<div class="doc-body">

Underlying contiguous `Array a` of rows.

</div>
</article>

<article class="doc-entry" id="v-to-list">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-list</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-to-list" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L110" title="View source at line 110">Source</a></span></div>
<div class="doc-body">

Materialize a sealed `Table Closed a` as a `List a` in canonical order.

</div>
</article>

<article class="doc-entry" id="v-to-set">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-set</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">oa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/ord/#c-Ord" title="relation/ord.Ord">Ord</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Closed" title="data/table.Closed">Closed</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/set/#t-Set" title="data/set.Set">Set</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-to-set" title="Permalink">#</a><a href="/packages/stdlib/data/table/source/#L114" title="View source at line 114">Source</a></span></div>
<div class="doc-body">

Materialize a sealed `Table Closed a` as an ordered `Set a`.

</div>
</article>

# Instances

Exported checked instances declared in this module. For law checking, see [rewrites and optimization](../../reference/12-rewrites-and-optimization.md).

<ul class="doc-module-instances">
<li id="i-Eq_Table"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span>) <span class="tok-variable">a</span>)</code> <span class="doc-inst-meta">Implicit · <code>data/table.Eq_Table</code></span></li>
<li id="i-Foldable_Table"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/category/foldable/#c-Foldable" title="category/foldable.Foldable">Foldable</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/table/#t-Table" title="data/table.Table">Table</a> <span class="tok-variable">mode</span>)</code> <span class="doc-inst-meta">Implicit · <code>data/table.Foldable_Table</code></span></li>
</ul>
