# data/array/edit

Checked immutable array range edits, predicate deletion, adjacent compaction, reversal and concatenation.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/array/edit</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/array/edit/source/">View source</a><a href="/packages/search/?q=%2Bdata/array/edit">Search module</a><a href="/reference-sources/data/array/edit.cinch" download="edit.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/array](../array.md), [data/list](../list.md), [data/nat](../nat.md), [data/option](../option.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Persistent edits over immutable arrays. Half-open ranges are checked
before constructing a result, and the original arrays remain usable.

</details>

<details class="doc-synopsis" open><summary>Synopsis (9 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-compact">compact</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">compact</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-compact-by">compact-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">compact-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-concat">concat</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">concat</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-delete-by">delete-by</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">delete-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-delete-range">delete-range</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">delete-range</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-insert">insert</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">insert</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-replace-range">replace-range</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">replace-range</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-reverse">reverse</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">reverse</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-update-at">update-at</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">update-at</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-compact">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">compact</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">equal</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-compact" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L81" title="View source at line 81">Source</a></span></div>
<div class="doc-body">

Remove adjacent duplicate values using element equality.

</div>
</article>

<article class="doc-entry" id="v-compact-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">compact-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-compact-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L66" title="View source at line 66">Source</a></span></div>
<div class="doc-body">

Keep the first element of each adjacent run. Compare each current
element with its immediate predecessor, passing the current element first.

</div>
</article>

<article class="doc-entry" id="v-concat">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">concat</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-concat" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L90" title="View source at line 90">Source</a></span></div>
<div class="doc-body">

Concatenate arrays in order, walking each input once. The temporary list
keeps earlier prefixes from being copied for every subsequent input.

</div>
</article>

<article class="doc-entry" id="v-delete-by">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">delete-by</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span>. (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-delete-by" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L51" title="View source at line 51">Source</a></span></div>
<div class="doc-body">

Delete each matching element. Run the predicate once per element from left to right.

</div>
</article>

<article class="doc-entry" id="v-delete-range">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">delete-range</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-delete-range" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L47" title="View source at line 47">Source</a></span></div>
<div class="doc-body">

Delete exactly the elements in the half-open range.

</div>
</article>

<article class="doc-entry" id="v-insert">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">insert</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-insert" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L43" title="View source at line 43">Source</a></span></div>
<div class="doc-body">

Insert all new elements at an index in the closed range from zero to length.

</div>
</article>

<article class="doc-entry" id="v-replace-range">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">replace-range</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-replace-range" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L32" title="View source at line 32">Source</a></span></div>
<div class="doc-body">

Replace [start,end) with the replacement's elements. Both bounds may
equal the array length; reversed or out-of-range bounds return None.

</div>
</article>

<article class="doc-entry" id="v-reverse">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">reverse</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-reverse" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L85" title="View source at line 85">Source</a></span></div>
<div class="doc-body">

Return the elements in reverse order.

</div>
</article>

<article class="doc-entry" id="v-update-at">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">update-at</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/array/" title="Array">Array</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-update-at" title="Permalink">#</a><a href="/packages/stdlib/data/array/edit/source/#L21" title="View source at line 21">Source</a></span></div>
<div class="doc-body">

Update the element at `i` by applying `f`.

Complexity: O(1) time and O(1) extra space when the array is uniquely owned
(`rc == 1`), moving the element out via a counted hole so nested containers
keep `rc == 1` and mutate in place inside `f`; O(n) copy when shared.

</div>
</article>
