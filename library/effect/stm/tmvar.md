# effect/stm/tmvar

A transactional variable that is either empty or full: take waits while empty, put waits while full. The building block for handoff and mutual exclusion inside transactions.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/stm/tmvar</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/stm/tmvar/source/">View source</a><a href="/packages/search/?q=%2Beffect/stm/tmvar">Search module</a><a href="/reference-sources/effect/stm/tmvar.cinch" download="tmvar.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [effect/stm](../stm.md).

<details class="doc-notes"><summary>Module notes</summary>

Effect.Stm.TMVar: a transactional variable that is either full or empty.

`tmvar-take` waits for a value and leaves the variable empty;
`tmvar-put` waits for room and leaves it full. Both wait by `retry`,
so they compose: a transaction that takes from two of them takes
both or neither, and `or-else` chooses between them.

Used as a lock, an empty variable is "held": take to acquire, put to
release. Used as a one-place channel, a put is a send and a take is
a receive, and the value changes hands at the taker's commit.

There is no fairness: when several tasks wait on one variable, the
next value goes to whichever of them commits first.

Module scheme (design/base-library.md): a concrete type over
`Effect.Stm`, shipped beside it.

</details>

<details class="doc-synopsis" open><summary>Synopsis (13 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-TMVar">TMVar</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TMVar</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-is-empty">is-empty</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-new-empty">new-empty</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-new-empty-io">new-empty-io</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new-empty-io</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/" title="STM">STM</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-new-io">new-io</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new-io</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/" title="STM">STM</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-put">put</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">put</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-read">read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-swap">swap</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">swap</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-take">take</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">take</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-try-put">try-put</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">try-put</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-try-read">try-read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">try-read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-try-take">try-take</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">try-take</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span>)</code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-TMVar">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TMVar</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-TMVar" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L25" title="View source at line 25">Source</a></span></div>
</article>

# Values

<article class="doc-entry" id="v-is-empty">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-empty" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L84" title="View source at line 84">Source</a></span></div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L32" title="View source at line 32">Source</a></span></div>
<div class="doc-body">

A full variable holding `x`.

</div>
</article>

<article class="doc-entry" id="v-new-empty">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-new-empty" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L35" title="View source at line 35">Source</a></span></div>
</article>

<article class="doc-entry" id="v-new-empty-io">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new-empty-io</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/" title="STM">STM</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new-empty-io" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L41" title="View source at line 41">Source</a></span></div>
</article>

<article class="doc-entry" id="v-new-io">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new-io</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/" title="STM">STM</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new-io" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L38" title="View source at line 38">Source</a></span></div>
</article>

<article class="doc-entry" id="v-put">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">put</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-put" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L51" title="View source at line 51">Source</a></span></div>
<div class="doc-body">

Fill the variable. Waits while it is full.

</div>
</article>

<article class="doc-entry" id="v-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-read" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L57" title="View source at line 57">Source</a></span></div>
<div class="doc-body">

The value, leaving it in place. Waits while the variable is empty.

</div>
</article>

<article class="doc-entry" id="v-swap">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">swap</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-swap" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L63" title="View source at line 63">Source</a></span></div>
<div class="doc-body">

Replace the value and answer the old one. Waits while empty.

</div>
</article>

<article class="doc-entry" id="v-take">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">take</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-take" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L45" title="View source at line 45">Source</a></span></div>
<div class="doc-body">

The value, leaving the variable empty. Waits while it is empty.

</div>
</article>

<article class="doc-entry" id="v-try-put">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">try-put</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-try-put" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L76" title="View source at line 76">Source</a></span></div>
<div class="doc-body">

`tmvar-put` that answers whether it filled the variable instead of
waiting.

</div>
</article>

<article class="doc-entry" id="v-try-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">try-read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-try-read" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L81" title="View source at line 81">Source</a></span></div>
</article>

<article class="doc-entry" id="v-try-take">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">try-take</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/tmvar/#t-TMVar" title="effect/stm/tmvar.TMVar">TMVar</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stm/#t-STM" title="effect/stm.STM">STM</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-try-take" title="Permalink">#</a><a href="/packages/stdlib/effect/stm/tmvar/source/#L69" title="View source at line 69">Source</a></span></div>
<div class="doc-body">

`tmvar-take` that answers `None` instead of waiting.

</div>
</article>
