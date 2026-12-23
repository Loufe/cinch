# data/det/lattice-cell

Generic monotonic semilattice cell (`LatticeCell a`).

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/det/lattice-cell</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/det/lattice-cell/source/">View source</a><a href="/packages/search/?q=%2Bdata/det/lattice-cell">Search module</a><a href="/reference-sources/data/det/lattice-cell.cinch" download="lattice-cell.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/monoid](../../algebra/monoid.md), [algebra/semigroup](../../algebra/semigroup.md), [algebra/semilattice](../../algebra/semilattice.md), [data/result](../result.md), [effect/concurrent/atomic](../../effect/concurrent/atomic.md), [effect/concurrent/mvar](../../effect/concurrent/mvar.md), [effect/det](../../effect/det.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Det.LatticeCell: generic monotonic semilattice cell (`LatticeCell a`).

The general LVar primitive parameterized by any bounded semilattice
(`Algebra.Semigroup` `<>`, `Algebra.Monoid` `mempty`, `Algebra.Semilattice`
commutativity + idempotence witness).

  * `lattice-new` initializes the cell to `mempty` (bottom).
  * `lattice-put` monotonically combines `delta` into the cell via `<>`.
    Because `<>` is associative, commutative, and idempotent, concurrent
    `lattice-put` calls always converge to the exact same value regardless
    of thread interleaving.
  * `lattice-is-at-least` tests the derived lattice order (`(want <> cur) == cur`).
  * `lattice-freeze` seals the cell against future puts and returns its final value.

</details>

<details class="doc-synopsis" open><summary>Synopsis (5 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-LatticeCell">LatticeCell</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">LatticeCell</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-freeze">freeze</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">freeze</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-is-at-least">is-at-least</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-at-least</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">sa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semigroup/#c-Semigroup" title="algebra/semigroup.Semigroup">Semigroup</a> <span class="tok-variable">a</span>, <span class="tok-variable">eq</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ma</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/monoid/#c-Monoid" title="algebra/monoid.Monoid">Monoid</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-put">put</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">put</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">sa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semigroup/#c-Semigroup" title="algebra/semigroup.Semigroup">Semigroup</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/det/#t-Error" title="effect/det.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-LatticeCell">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">LatticeCell</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-LatticeCell" title="Permalink">#</a><a href="/packages/stdlib/data/det/lattice-cell/source/#L30" title="View source at line 30">Source</a></span></div>
<div class="doc-body">

A monotonic semilattice cell. Constructors are private.

</div>
</article>

# Values

<article class="doc-entry" id="v-freeze">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">freeze</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Nonempty</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-freeze" title="Permalink">#</a><a href="/packages/stdlib/data/det/lattice-cell/source/#L56" title="View source at line 56">Source</a></span></div>
<div class="doc-body">

Freeze the cell (rejecting future puts) and return its final converged value.

</div>
</article>

<article class="doc-entry" id="v-is-at-least">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-at-least</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">sa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semigroup/#c-Semigroup" title="algebra/semigroup.Semigroup">Semigroup</a> <span class="tok-variable">a</span>, <span class="tok-variable">eq</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-at-least" title="Permalink">#</a><a href="/packages/stdlib/data/det/lattice-cell/source/#L51" title="View source at line 51">Source</a></span></div>
<div class="doc-body">

Return `True` if the cell's current value is at least `want` in the
semilattice order.

</div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">ma</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/monoid/#c-Monoid" title="algebra/monoid.Monoid">Monoid</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/data/det/lattice-cell/source/#L34" title="View source at line 34">Source</a></span></div>
<div class="doc-body">

Allocate a `LatticeCell a` initialized to `mempty`.

</div>
</article>

<article class="doc-entry" id="v-put">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">put</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">sa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semigroup/#c-Semigroup" title="algebra/semigroup.Semigroup">Semigroup</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/det/lattice-cell/#t-LatticeCell" title="data/det/lattice-cell.LatticeCell">LatticeCell</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/det/#t-Error" title="effect/det.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-put" title="Permalink">#</a><a href="/packages/stdlib/data/det/lattice-cell/source/#L38" title="View source at line 38">Source</a></span></div>
<div class="doc-body">

Monotonically combine `delta` into the cell using `<>`.

</div>
</article>
