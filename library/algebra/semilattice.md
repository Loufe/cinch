# algebra/semilattice

Bounded semilattices as law-refinement witnesses over `algebra/semigroup` (`<>`) and `algebra/monoid` (`mempty`).

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import algebra/semilattice</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/algebra/semilattice/source/">View source</a><a href="/packages/search/?q=%2Balgebra/semilattice">Search module</a><a href="/reference-sources/algebra/semilattice.cinch" download="semilattice.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/monoid](monoid.md), [algebra/semigroup](semigroup.md), [relation/eq](../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Algebra.Semilattice: bounded semilattices as law-refinement witnesses over
`Algebra.Semigroup` (`<>`) and `Algebra.Monoid` (`mempty`).

A bounded semilattice is a commutative, idempotent monoid:
  * associativity and identity come from `Semigroup` / `Monoid` (`<>`, `mempty`),
  * commutativity (`x <> y == y <> x`) ensures concurrent combines are order-independent,
  * idempotence (`x <> x == x`) ensures duplicate combines are no-ops and induces
    a canonical partial order (`is-at-least target cur = (target <> cur) == cur`).

Reusing `<>` and `mempty` avoids inventing separate `bot`/`join`/`leq` method names
and matches Cinch's no-superbundle algebra convention (`Algebra.Monoid`, `Algebra.Commutative`).

</details>

<details class="doc-synopsis" open><summary>Synopsis (3 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#c-Semilattice">Semilattice</a><code class="syn-sig"><span class="tok-keyword">signature</span> <strong class="doc-decl-name tok-constructor">Semilattice</strong> <span class="tok-variable">a</span></code></li><li class="syn-sub"><a class="syn-name" href="#m-Semilattice-witness">witness</a><code class="syn-sig"><strong class="tok-variable">witness</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">dict</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-is-at-least">is-at-least</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-at-least</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">sa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semigroup/#c-Semigroup" title="algebra/semigroup.Semigroup">Semigroup</a> <span class="tok-variable">a</span>, <span class="tok-variable">eq</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li></ul>
</details>

# Signatures

<article class="doc-entry" id="c-Semilattice">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">signature</span> <strong class="doc-decl-name tok-constructor">Semilattice</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#c-Semilattice" title="Permalink">#</a><a href="/packages/stdlib/algebra/semilattice/source/#L21" title="View source at line 21">Source</a></span></div>
<div class="doc-body">

Witness that `(a, mempty, <>)` is commutative and idempotent (a bounded semilattice).

<div class="doc-children"><h4>Methods</h4><ul><li id="m-Semilattice-witness"><div class="doc-method-row"><code><strong class="tok-variable">witness</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">dict</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#m-Semilattice-witness" title="Permalink">#</a><a href="/packages/stdlib/algebra/semilattice/source/#L22">Source</a></span></div></li></ul></div>
<details class="doc-instances"><summary>Instances (3)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/monoid/#t-All" title="algebra/monoid.All">All</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/algebra/semilattice/#instances">algebra/semilattice</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/monoid/#t-Any" title="algebra/monoid.Any">Any</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/algebra/semilattice/#instances">algebra/semilattice</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> (<span class="tok-variable">t</span>, <span class="tok-variable">u</span>)</code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/algebra/semilattice/#instances">algebra/semilattice</a></span></li></ul></details>
</div>
</article>

# Values

<article class="doc-entry" id="v-is-at-least">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-at-least</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">sa</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semigroup/#c-Semigroup" title="algebra/semigroup.Semigroup">Semigroup</a> <span class="tok-variable">a</span>, <span class="tok-variable">eq</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <span class="tok-variable">a</span>, <span class="tok-variable">sl</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-at-least" title="Permalink">#</a><a href="/packages/stdlib/algebra/semilattice/source/#L29" title="View source at line 29">Source</a></span></div>
<div class="doc-body">

Derived lattice partial order: `is-at-least want cur` holds iff `want`
adds no new information to `cur` (`want <> cur == cur`).

</div>
</article>

# Instances

Exported checked instances declared in this module. For law checking, see [rewrites and optimization](../../reference/12-rewrites-and-optimization.md).

<ul class="doc-module-instances">
<li id="i-Semilattice_All"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/monoid/#t-All" title="algebra/monoid.All">All</a></code> <span class="doc-inst-meta">Implicit · <code>algebra/semilattice.Semilattice_All</code></span><div class="doc-child-prose">Boolean conjunction (All) is commutative and idempotent.</div></li>
<li id="i-Semilattice_Any"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/monoid/#t-Any" title="algebra/monoid.Any">Any</a></code> <span class="doc-inst-meta">Implicit · <code>algebra/semilattice.Semilattice_Any</code></span><div class="doc-child-prose">Boolean disjunction (Any) is commutative and idempotent.</div></li>
<li id="i-Semilattice_Pair"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/semilattice/#c-Semilattice" title="algebra/semilattice.Semilattice">Semilattice</a> (<span class="tok-variable">t</span>, <span class="tok-variable">u</span>)</code> <span class="doc-inst-meta">Implicit · <code>algebra/semilattice.Semilattice_Pair</code></span><div class="doc-child-prose">Structural: pairs of semilattices are componentwise semilattices.</div></li>
</ul>
