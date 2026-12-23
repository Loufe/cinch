# effect/state

State threaded through one mutable cell in a private region.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/state</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/state/source/">View source</a><a href="/packages/search/?q=%2Beffect/state">Search module</a><a href="/reference-sources/effect/state.cinch" download="state.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../data/core.md), [data/mutable](../data/mutable.md), [data/mutable/var](../data/mutable/var.md).

<details class="doc-notes"><summary>Module notes</summary>

Effect.State: state threaded through one mutable cell.

`run-state s action` makes a fresh `Data.Mutable.Var` holding `s` in a
private region `r`, passes it to `action`, and returns the action's
result with the final state. Inside, `get`, `put`, `modify`, `gets` and
`state` read and write that cell directly: there is no handler frame
and no continuation, and each operation is one slot read or write in
the `Mut r` row.

  count-leaves: forall r. Var r Nat -> Tree -> [Mut r] Unit
  count-leaves counter t = case t of
    Leaf -> modify counter (\n -> n + 1)
    Node l r -> do
      count-leaves counter l
      count-leaves counter r

  leaves: Tree -> Nat
  leaves t = exec-state 0 (\counter -> count-leaves counter t)

Migrating state-passing code. A function written as `s -> (a, s)` runs
inside a `run-state` block through `state`, and a cell computation runs
from state-passing code through `run-state`, so a pass can move to the
cell one function at a time:

  step: Input -> Store -> (Output, Store)          -- unchanged caller
  step input st = run-state st (\cell -> step-in cell input)

  step-in: forall r. Var r Store -> Input -> [Mut r] Output
  step-in cell input = do
    a <- state cell (legacy-helper input)          -- unchanged callee
    ...

`modify` and `state` move the value out of the cell and back
(`var-modify`/`var-modify-with`), so a uniquely held state is updated in
place; `get` shares it with the cell, so prefer `gets` for a projection.

Named refusals: the region is private to `run-state` (the cell cannot
escape); the state is not shared across tasks (`Effect.Stm` is the
shared cell); and a `run-state` block has no other effects in its row.

</details>

<details class="doc-synopsis" open><summary>Synopsis (8 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-eval">eval</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">eval</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-exec">exec</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">exec</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">s</span></code></li><li><a class="syn-name" href="#v-get">get</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">get</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">s</span></code></li><li><a class="syn-name" href="#v-gets">gets</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">gets</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-modify">modify</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">modify</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">s</span>) <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-put">put</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">put</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-run">run</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">run</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span>, <span class="tok-variable">s</span>)</code></li><li><a class="syn-name" href="#v-state">state</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span>, <span class="tok-variable">s</span>)) <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-eval">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">eval</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-eval" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L79" title="View source at line 79">Source</a></span></div>
<div class="doc-body">

The result alone.

</div>
</article>

<article class="doc-entry" id="v-exec">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">exec</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">s</span></code><span class="doc-sig-links"><a href="#v-exec" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L84" title="View source at line 84">Source</a></span></div>
<div class="doc-body">

The final state alone.

</div>
</article>

<article class="doc-entry" id="v-get">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">get</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">s</span></code><span class="doc-sig-links"><a href="#v-get" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L49" title="View source at line 49">Source</a></span></div>
<div class="doc-body">

The current state.

</div>
</article>

<article class="doc-entry" id="v-gets">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">gets</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-gets" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L61" title="View source at line 61">Source</a></span></div>
<div class="doc-body">

A projection of the current state.

</div>
</article>

<article class="doc-entry" id="v-modify">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">modify</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">s</span>) <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-modify" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L57" title="View source at line 57">Source</a></span></div>
<div class="doc-body">

Update the state in place.

</div>
</article>

<article class="doc-entry" id="v-put">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">put</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-put" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L53" title="View source at line 53">Source</a></span></div>
<div class="doc-body">

Replace the state.

</div>
</article>

<article class="doc-entry" id="v-run">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">run</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span>, <span class="tok-variable">s</span>)</code><span class="doc-sig-links"><a href="#v-run" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L71" title="View source at line 71">Source</a></span></div>
<div class="doc-body">

Run `action` on a fresh cell holding `s`; the result and the final
state.

</div>
</article>

<article class="doc-entry" id="v-state">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) <span class="tok-variable">s</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/var/#t-Var" title="data/mutable/var.Var">Var</a> <span class="tok-variable">r</span> <span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">s</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span>, <span class="tok-variable">s</span>)) <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span>] <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-state" title="Permalink">#</a><a href="/packages/stdlib/effect/state/source/#L66" title="View source at line 66">Source</a></span></div>
<div class="doc-body">

Run a state-passing step against the current state: its result is
returned and its final state stored.

</div>
</article>
