# data/mutable/union-find

Disjoint sets with union by size and path halving: near-constant find, union and same-set queries, and appendable elements.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/mutable/union-find</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/mutable/union-find/source/">View source</a><a href="/packages/search/?q=%2Bdata/mutable/union-find">Search module</a><a href="/reference-sources/data/mutable/union-find.cinch" download="union-find.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/machine](../machine.md), [data/option](../option.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Mutable.UnionFind: disjoint sets (union-find), as in every
compiler's type unifier and every Kruskal.

Elements are the Nats 0 .. n - 1, `union-find-add` appends one more.
Each element keeps a parent word and each root its set's size, both in
raw slot arrays. `union-find-find` halves paths as it walks (every node
on the way is pointed at its grandparent), and `union-find-union` hangs
the smaller set under the larger, which together make a sequence of m
operations cost O(m alpha(n)), effectively constant per operation.

The trusted core is the private `cinch.runtime.slots*` imports (the
compiler's `slots.rs`); none of them leaves the module. Every word below
the element count is written when its element is added.

</details>

<details class="doc-synopsis" open><summary>Synopsis (9 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-UnionFind">UnionFind</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">UnionFind</strong> <span class="tok-variable">r</span></code></li><li><a class="syn-name" href="#v-add">add</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">add</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-find">find</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">find</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-length">length</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">length</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span></code></li><li><a class="syn-name" href="#v-same">same</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">same</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-set-count">set-count</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">set-count</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-set-size">set-size</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">set-size</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-union">union</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">union</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-UnionFind">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">UnionFind</strong> <span class="tok-variable">r</span></code><span class="doc-sig-links"><a href="#t-UnionFind" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L30" title="View source at line 30">Source</a></span></div>
<div class="doc-body">

The header (element count, set count) and one cell holding the
words: parent of element i at 2i, size of the set rooted at i at
2i + 1.

</div>
</article>

# Values

<article class="doc-entry" id="v-add">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">add</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-add" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L76" title="View source at line 76">Source</a></span></div>
<div class="doc-body">

A new singleton set: its element.

</div>
</article>

<article class="doc-entry" id="v-find">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">find</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-find" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L111" title="View source at line 111">Source</a></span></div>
<div class="doc-body">

The representative of x's set (`None` when x is not an element).

</div>
</article>

<article class="doc-entry" id="v-length">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">length</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-length" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L102" title="View source at line 102">Source</a></span></div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L60" title="View source at line 60">Source</a></span></div>
<div class="doc-body">

`n` singleton sets.

</div>
</article>

<article class="doc-entry" id="v-same">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">same</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-same" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L158" title="View source at line 158">Source</a></span></div>
</article>

<article class="doc-entry" id="v-set-count">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">set-count</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-set-count" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L106" title="View source at line 106">Source</a></span></div>
<div class="doc-body">

The number of disjoint sets.

</div>
</article>

<article class="doc-entry" id="v-set-size">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">set-size</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-set-size" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L167" title="View source at line 167">Source</a></span></div>
<div class="doc-body">

The size of x's set (0 when x is not an element).

</div>
</article>

<article class="doc-entry" id="v-union">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">union</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/union-find/#t-UnionFind" title="data/mutable/union-find.UnionFind">UnionFind</a> <span class="tok-variable">r</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-union" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/union-find/source/#L132" title="View source at line 132">Source</a></span></div>
<div class="doc-body">

Merge the sets of x and y: `True` when they were separate (and both
are elements).

</div>
</article>
