# effect/concurrent/rwlock

A native reader-writer lock box (`RwLock a`).

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/concurrent/rwlock</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/concurrent/rwlock/source/">View source</a><a href="/packages/search/?q=%2Beffect/concurrent/rwlock">Search module</a><a href="/reference-sources/effect/concurrent/rwlock.cinch" download="rwlock.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/option](../../data/option.md).

<details class="doc-notes"><summary>Module notes</summary>

A native reader-writer lock box (`RwLock a`).

Multiple concurrent readers access the stored value without serializing
behind a single mutex; writers take exclusive access to replace the value.
Constructors are private; handles are `Copy`, and sharing across tasks
requires the stored value type `a` to be `Share`.

</details>

<details class="doc-synopsis" open><summary>Synopsis (7 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-RwLock">RwLock</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">RwLock</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-read">read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-swap">swap</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">swap</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-try-read">try-read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">try-read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-try-write">try-write</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">try-write</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-write">write</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">write</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-RwLock">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">RwLock</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-RwLock" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L13" title="View source at line 13">Source</a></span></div>
<div class="doc-body">

A shared reader-writer lock protecting a value of type `a`.

</div>
</article>

# Values

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L24" title="View source at line 24">Source</a></span></div>
<div class="doc-body">

Create a new reader-writer lock initialized to `x`.

</div>
</article>

<article class="doc-entry" id="v-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-read" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L28" title="View source at line 28">Source</a></span></div>
<div class="doc-body">

Acquire shared read access and return a caller-owned reference to the stored value.

</div>
</article>

<article class="doc-entry" id="v-swap">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">swap</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-swap" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L36" title="View source at line 36">Source</a></span></div>
<div class="doc-body">

Acquire exclusive write access, replace the stored value, and return the previous value.

</div>
</article>

<article class="doc-entry" id="v-try-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">try-read</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-try-read" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L40" title="View source at line 40">Source</a></span></div>
<div class="doc-body">

Non-blocking shared read: returns `Some value` if not write-locked, or `None` if contended.

</div>
</article>

<article class="doc-entry" id="v-try-write">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">try-write</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-try-write" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L44" title="View source at line 44">Source</a></span></div>
<div class="doc-body">

Non-blocking exclusive write: replaces the value and returns `True` if uncontended, else `False`.

</div>
</article>

<article class="doc-entry" id="v-write">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">write</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/rwlock/#t-RwLock" title="effect/concurrent/rwlock.RwLock">RwLock</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-write" title="Permalink">#</a><a href="/packages/stdlib/effect/concurrent/rwlock/source/#L32" title="View source at line 32">Source</a></span></div>
<div class="doc-body">

Acquire exclusive write access and replace the stored value.

</div>
</article>
