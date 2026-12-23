# data/det/grow-counter

Monotonic additive concurrent counter (`GrowCounter`).

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/det/grow-counter</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/det/grow-counter/source/">View source</a><a href="/packages/search/?q=%2Bdata/det/grow-counter">Search module</a><a href="/reference-sources/data/det/grow-counter.cinch" download="grow-counter.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/result](../result.md), [effect/concurrent/atomic](../../effect/concurrent/atomic.md), [effect/det](../../effect/det.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Det.GrowCounter: monotonic additive concurrent counter (`GrowCounter`).

A deterministic counter LVar whose value only increases via `grow-counter-add`.
Threshold waits (`grow-counter-await-at-least`) block until the counter
reaches at least `want`, which is order-independent across schedules.

</details>

<details class="doc-synopsis" open><summary>Synopsis (5 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-GrowCounter">GrowCounter</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">GrowCounter</strong></code></li><li><a class="syn-name" href="#v-add">add</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">add</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/det/#t-Error" title="effect/det.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-await-at-least">await-at-least</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">await-at-least</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-freeze">freeze</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">freeze</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-GrowCounter">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">GrowCounter</strong></code><span class="doc-sig-links"><a href="#t-GrowCounter" title="Permalink">#</a><a href="/packages/stdlib/data/det/grow-counter/source/#L16" title="View source at line 16">Source</a></span></div>
<div class="doc-body">

A monotonic additive counter cell. Constructors are private.

</div>
</article>

# Values

<article class="doc-entry" id="v-add">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">add</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/det/#t-Error" title="effect/det.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-add" title="Permalink">#</a><a href="/packages/stdlib/data/det/grow-counter/source/#L24" title="View source at line 24">Source</a></span></div>
<div class="doc-body">

Monotonically add `delta` to the counter.

</div>
</article>

<article class="doc-entry" id="v-await-at-least">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">await-at-least</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-await-at-least" title="Permalink">#</a><a href="/packages/stdlib/data/det/grow-counter/source/#L34" title="View source at line 34">Source</a></span></div>
<div class="doc-body">

Wait until the counter reaches at least `want`.

</div>
</article>

<article class="doc-entry" id="v-freeze">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">freeze</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-freeze" title="Permalink">#</a><a href="/packages/stdlib/data/det/grow-counter/source/#L40" title="View source at line 40">Source</a></span></div>
<div class="doc-body">

Freeze the counter (rejecting future adds) and return its final total.

</div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/grow-counter/#t-GrowCounter" title="data/det/grow-counter.GrowCounter">GrowCounter</a></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/data/det/grow-counter/source/#L20" title="View source at line 20">Source</a></span></div>
<div class="doc-body">

Allocate a `GrowCounter` starting at `0`.

</div>
</article>
