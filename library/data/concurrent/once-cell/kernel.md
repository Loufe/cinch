# data/concurrent/once-cell/kernel

Single-source-of-truth sans-I/O state-transition kernel for `data/concurrent/once-cell`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/concurrent/once-cell/kernel</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/">View source</a><a href="/packages/search/?q=%2Bdata/concurrent/once-cell/kernel">Search module</a><a href="/reference-sources/data/concurrent/once-cell/kernel.cinch" download="kernel.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../../bool.md), [data/machine](../../machine.md).

<details class="doc-notes"><summary>Module notes</summary>

Single-source-of-truth sans-I/O state-transition kernel for
`Data.Concurrent.OnceCell`.

Wired directly into both `Data.Concurrent.OnceCell` (live atomic CAS guards)
and the `by bv_decide` safety proofs below. Breaking any transition guard
causes compilation to fail with a concrete SAT counterexample.

</details>

<details class="doc-synopsis" open><summary>Synopsis (9 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-once-can-claim">once-can-claim</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-can-claim</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-once-can-publish">once-can-publish</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-can-publish</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-once-computing">once-computing</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-computing</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-once-empty">once-empty</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-empty</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-once-evt-claim">once-evt-claim</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-evt-claim</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-once-evt-publish">once-evt-publish</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-evt-publish</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-once-is-ready">once-is-ready</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-is-ready</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-once-ready">once-ready</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-ready</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-once-step">once-step</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">once-step</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-once-can-claim">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-can-claim</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-once-can-claim" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L50" title="View source at line 50">Source</a></span></div>
<div class="doc-body">

True iff a thread may claim exclusive initialization right (Empty -> Computing).

</div>
</article>

<article class="doc-entry" id="v-once-can-publish">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-can-publish</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-once-can-publish" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L56" title="View source at line 56">Source</a></span></div>
<div class="doc-body">

True iff the claiming thread may publish the initialized value (Computing -> Ready).

</div>
</article>

<article class="doc-entry" id="v-once-computing">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-computing</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-once-computing" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L23" title="View source at line 23">Source</a></span></div>
</article>

<article class="doc-entry" id="v-once-empty">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-empty</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-once-empty" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L18" title="View source at line 18">Source</a></span></div>
</article>

<article class="doc-entry" id="v-once-evt-claim">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-evt-claim</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-once-evt-claim" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L33" title="View source at line 33">Source</a></span></div>
</article>

<article class="doc-entry" id="v-once-evt-publish">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-evt-publish</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-once-evt-publish" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L38" title="View source at line 38">Source</a></span></div>
</article>

<article class="doc-entry" id="v-once-is-ready">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-is-ready</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-once-is-ready" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L44" title="View source at line 44">Source</a></span></div>
<div class="doc-body">

True iff the cell is in the terminal initialized state.

</div>
</article>

<article class="doc-entry" id="v-once-ready">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-ready</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-once-ready" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L28" title="View source at line 28">Source</a></span></div>
</article>

<article class="doc-entry" id="v-once-step">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">once-step</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-once-step" title="Permalink">#</a><a href="/packages/stdlib/data/concurrent/once-cell/kernel/source/#L63" title="View source at line 63">Source</a></span></div>
<div class="doc-body">

Pure state transition for `OnceCell` (`Empty -> Computing -> Ready`).
Any invalid event or state is a no-op leaving `state` unchanged.

</div>
</article>
