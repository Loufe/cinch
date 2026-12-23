# data/search

Indexed binary search with monotone predicates, insertion positions and effectful three-way comparisons.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/search</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/search/source/">View source</a><a href="/packages/search/?q=%2Bdata/search">Search module</a><a href="/reference-sources/data/search.cinch" download="search.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](bool.md), [data/machine](machine.md), [data/ordering](ordering.md).

<details class="doc-notes"><summary>Module notes</summary>

Binary search over `U64` indices. Callbacks may compute, read or
compare elements on demand. Only indices below the supplied size are probed.

</details>

<details class="doc-synopsis" open><summary>Synopsis (2 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-find">find</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">find</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code></li><li><a class="syn-name" href="#v-first">first</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">first</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-find">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">find</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>)</code><span class="doc-sig-links"><a href="#v-find" title="Permalink">#</a><a href="/packages/stdlib/data/search/source/#L24" title="View source at line 24">Source</a></span></div>
<div class="doc-body">

Find the first equal element or its insertion index. The callback compares
the sought key to the indexed element, returning GT, then EQ, then LT across
an ascending sequence. Empty ranges perform no comparisons.

</div>
</article>

<article class="doc-entry" id="v-first">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">first</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-first" title="Permalink">#</a><a href="/packages/stdlib/data/search/source/#L11" title="View source at line 11">Source</a></span></div>
<div class="doc-body">

Return the first index whose predicate is true, or the size when none
qualifies. The predicate must be false on a prefix and true thereafter.

</div>
</article>
