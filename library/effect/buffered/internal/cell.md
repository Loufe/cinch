# effect/buffered/internal/cell

Initialized opaque continuation cells whose allocation, observation and replacement require their I/O region.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/buffered/internal/cell</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/buffered/internal/cell/source/">View source</a><a href="/packages/search/?q=%2Beffect/buffered/internal/cell">Search module</a><a href="/reference-sources/effect/buffered/internal/cell.cinch" download="cell.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

<details class="doc-notes"><summary>Module notes</summary>

Internal managed continuation cells whose allocation, reads and writes require I/O.
The sole slot is initialized before a cell can be observed. Neither its array
nor a raw address is exported; the runtime retains and releases stored values.

</details>

<details class="doc-synopsis" open><summary>Synopsis (4 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-IoCell">IoCell</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">IoCell</strong> <span class="tok-variable">r</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">r</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/internal/cell/#t-IoCell" title="effect/buffered/internal/cell.IoCell">IoCell</a> <span class="tok-variable">r</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-read">read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">r</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/internal/cell/#t-IoCell" title="effect/buffered/internal/cell.IoCell">IoCell</a> <span class="tok-variable">r</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-write">write</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">write</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">r</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/internal/cell/#t-IoCell" title="effect/buffered/internal/cell.IoCell">IoCell</a> <span class="tok-variable">r</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-IoCell">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">IoCell</strong> <span class="tok-variable">r</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-IoCell" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/internal/cell/source/#L16" title="View source at line 16">Source</a></span></div>
<div class="doc-body">

An initialized managed slot, scoped by its I/O region and value type.

</div>
</article>

# Values

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">r</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/internal/cell/#t-IoCell" title="effect/buffered/internal/cell.IoCell">IoCell</a> <span class="tok-variable">r</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/internal/cell/source/#L21" title="View source at line 21">Source</a></span></div>
<div class="doc-body">

Allocate exactly one slot and initialize it before returning the opaque cell.

</div>
</article>

<article class="doc-entry" id="v-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">r</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/internal/cell/#t-IoCell" title="effect/buffered/internal/cell.IoCell">IoCell</a> <span class="tok-variable">r</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-read" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/internal/cell/source/#L26" title="View source at line 26">Source</a></span></div>
<div class="doc-body">

Retain and observe the cell's current value through the managed slot operation.

</div>
</article>

<article class="doc-entry" id="v-write">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">write</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">r</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/internal/cell/#t-IoCell" title="effect/buffered/internal/cell.IoCell">IoCell</a> <span class="tok-variable">r</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-write" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/internal/cell/source/#L30" title="View source at line 30">Source</a></span></div>
<div class="doc-body">

Replace the initialized value, retaining the replacement and releasing the previous value.

</div>
</article>
