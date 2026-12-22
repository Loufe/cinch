# data/det/promise

Write-once deterministic single-assignment cell (`Promise a`).

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/det/promise</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/det/promise/source/">View source</a><a href="/packages/search/?q=%2Bdata/det/promise">Search module</a><a href="/reference-sources/data/det/promise.cinch" download="promise.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/option](../option.md), [data/result](../result.md), [effect/concurrent/mvar](../../effect/concurrent/mvar.md), [effect/det](../../effect/det.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Det.Promise: write-once deterministic single-assignment cell (`Promise a`).

Known in PL literature as an `IVar` (a flat-lattice LVar: `Empty < Full a < Conflict`).
Any number of parallel tasks may `promise-await` the cell; once a producer calls
`promise-fulfill`, all waiters wake and observe the exact same value. Fulfilling
twice with an equal value is idempotent (`Ok ()`); fulfilling with a distinct value
returns `Err (DetConflict ...)`.

</details>

<details class="doc-synopsis" open><summary>Synopsis (5 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Promise">Promise</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Promise</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-await">await</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">await</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-fulfill">fulfill</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fulfill</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">eq</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/det/#t-Error" title="effect/det.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-try-read">try-read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">try-read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Promise">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Promise</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-Promise" title="Permalink">#</a><a href="/packages/stdlib/data/det/promise/source/#L20" title="View source at line 20">Source</a></span></div>
<div class="doc-body">

A write-once deterministic promise cell. Constructors are private.

</div>
</article>

# Values

<article class="doc-entry" id="v-await">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">await</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-await" title="Permalink">#</a><a href="/packages/stdlib/data/det/promise/source/#L51" title="View source at line 51">Source</a></span></div>
<div class="doc-body">

Block the calling fiber until `p` is fulfilled, then return its value.

</div>
</article>

<article class="doc-entry" id="v-fulfill">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fulfill</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">eq</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/det/#t-Error" title="effect/det.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-fulfill" title="Permalink">#</a><a href="/packages/stdlib/data/det/promise/source/#L33" title="View source at line 33">Source</a></span></div>
<div class="doc-body">

Fulfill `p` with `val`.
Succeeds (`Ok ()`) if `p` was empty or already held an equal value;
returns `Err (DetConflict ...)` if `p` was already fulfilled with a different value.

</div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/data/det/promise/source/#L24" title="View source at line 24">Source</a></span></div>
<div class="doc-body">

Allocate an empty `Promise`.

</div>
</article>

<article class="doc-entry" id="v-try-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">try-read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/promise/#t-Promise" title="data/det/promise.Promise">Promise</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-try-read" title="Permalink">#</a><a href="/packages/stdlib/data/det/promise/source/#L47" title="View source at line 47">Source</a></span></div>
<div class="doc-body">

Non-blocking inspection of `p` (`None` if not yet fulfilled).

</div>
</article>
