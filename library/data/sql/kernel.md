# data/sql/kernel

Single-source-of-truth executable SQL transaction, savepoint, XA, and connection-pool checkin hygiene kernels shared by `effect/sql/backend`, `packages/postgres`, future dialect drivers (such as MySQL), and the compile-time TLA+ model checker (`SqlTxMachine`, `SqlPoolHygieneMachine`).

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/sql/kernel</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/sql/kernel/source/">View source</a><a href="/packages/search/?q=%2Bdata/sql/kernel">Search module</a><a href="/reference-sources/data/sql/kernel.cinch" download="kernel.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/semigroup](../../algebra/semigroup.md), [data/bool](../bool.md), [data/machine](../machine.md), [data/nat](../nat.md), [data/option](../option.md), [relation/eq](../../relation/eq.md), [relation/ord](../../relation/ord.md), [text/show](../../text/show.md).

<details class="doc-notes"><summary>Module notes</summary>

Single-source-of-truth executable SQL transaction, savepoint, XA, and
connection-pool checkin hygiene kernels shared by `effect/sql/backend`,
`packages/postgres`, future dialect drivers (such as MySQL), and the
compile-time TLA+ model checker (`SqlTxMachine`, `SqlPoolHygieneMachine`).

The public API exposes algebraic domain types (`TxPhase`, `TxEvent`, `TxState`,
`CheckinInput`, `CheckinAction`) with `Eq` and `Show` instances, backed 1-to-1
by packed POD transition kernels proved across all machine states via `by bv_decide`.

</details>

<details class="doc-synopsis"><summary>Synopsis (41 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-AbsPoolModelState">AbsPoolModelState</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">AbsPoolModelState</strong></code></li><li><a class="syn-name" href="#t-AbsTxModelState">AbsTxModelState</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">AbsTxModelState</strong></code></li><li><a class="syn-name" href="#t-CheckinAction">CheckinAction</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">CheckinAction</strong></code></li><li><a class="syn-name" href="#t-CheckinInput">CheckinInput</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">CheckinInput</strong></code></li><li><a class="syn-name" href="#t-SqlPoolSpecState">SqlPoolSpecState</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">SqlPoolSpecState</strong></code></li><li><a class="syn-name" href="#t-TxEvent">TxEvent</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxEvent</strong></code></li><li><a class="syn-name" href="#t-TxPhase">TxPhase</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxPhase</strong></code></li><li><a class="syn-name" href="#t-TxSpecState">TxSpecState</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxSpecState</strong></code></li><li><a class="syn-name" href="#t-TxState">TxState</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxState</strong></code></li><li><a class="syn-name" href="#t-TxKernelPod">TxKernelPod</a><code class="syn-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">TxKernelPod</strong> = <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-abs-pool-checkout">abs-pool-checkout</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-pool-checkout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code></li><li><a class="syn-name" href="#v-abs-pool-init">abs-pool-init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-pool-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code></li><li><a class="syn-name" href="#v-abs-pool-return">abs-pool-return</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-pool-return</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code></li><li><a class="syn-name" href="#v-abs-tx-abort">abs-tx-abort</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-tx-abort</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code></li><li><a class="syn-name" href="#v-abs-tx-begin">abs-tx-begin</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-tx-begin</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code></li><li><a class="syn-name" href="#v-abs-tx-commit">abs-tx-commit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-tx-commit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code></li><li><a class="syn-name" href="#v-abs-tx-init">abs-tx-init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs-tx-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code></li><li><a class="syn-name" href="#v-action-from-code">action-from-code</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">action-from-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code></li><li><a class="syn-name" href="#v-decide-checkin">decide-checkin</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">decide-checkin</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinInput" title="data/sql/kernel.CheckinInput">CheckinInput</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code></li><li><a class="syn-name" href="#v-event-to-code">event-to-code</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">event-to-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-phase-from-code">phase-from-code</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">phase-from-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code></li><li><a class="syn-name" href="#v-phase-to-code">phase-to-code</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">phase-to-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-pod-checkin-action">pod-checkin-action</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-checkin-action</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-pod-init">pod-init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-pod-ok">pod-ok</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-ok</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-pod-phase">pod-phase</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-phase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-pod-read-only">pod-read-only</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-read-only</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-pod-sp-depth">pod-sp-depth</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-sp-depth</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-pod-step">pod-step</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pod-step</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-pool-step-checkin">pool-step-checkin</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pool-step-checkin</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code></li><li><a class="syn-name" href="#v-pool-step-checkout">pool-step-checkout</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pool-step-checkout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code></li><li><a class="syn-name" href="#v-pool-step-dirty-sess">pool-step-dirty-sess</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pool-step-dirty-sess</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code></li><li><a class="syn-name" href="#v-pool-step-dirty-tx">pool-step-dirty-tx</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pool-step-dirty-tx</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code></li><li><a class="syn-name" href="#v-sql-pool-spec-init">sql-pool-spec-init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sql-pool-spec-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code></li><li><a class="syn-name" href="#v-sql-pool-view">sql-pool-view</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sql-pool-view</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code></li><li><a class="syn-name" href="#v-sql-tx-spec-init">sql-tx-spec-init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sql-tx-spec-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxSpecState" title="data/sql/kernel.TxSpecState">TxSpecState</a></code></li><li><a class="syn-name" href="#v-sql-tx-view">sql-tx-view</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sql-tx-view</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxSpecState" title="data/sql/kernel.TxSpecState">TxSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code></li><li><a class="syn-name" href="#v-sqlPoolCheckoutsDrain">sqlPoolCheckoutsDrain</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sqlPoolCheckoutsDrain</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-sqlPoolHygieneSafety">sqlPoolHygieneSafety</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sqlPoolHygieneSafety</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-step-tx">step-tx</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">step-tx</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code></li><li><a class="syn-name" href="#v-tx-init">tx-init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">tx-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-AbsPoolModelState">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">AbsPoolModelState</strong></code><span class="doc-sig-links"><a href="#t-AbsPoolModelState" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Constructors</h4><ul><li id="k-AbsPoolModelState"><code><strong class="tok-constructor">AbsPoolModelState</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">in-use</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">completed</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-AbsTxModelState">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">AbsTxModelState</strong></code><span class="doc-sig-links"><a href="#t-AbsTxModelState" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L446" title="View source at line 446">Source</a></span></div>
<div class="doc-body">

Abstract atomic transaction specification refined by `SqlTxMachine`.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-AbsTxModelState"><code><strong class="tok-constructor">AbsTxModelState</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">in-tx</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">committed</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">aborted</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-CheckinAction">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">CheckinAction</strong></code><span class="doc-sig-links"><a href="#t-CheckinAction" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L105" title="View source at line 105">Source</a></span></div>
<div class="doc-body">

Mandatory hygiene action required before a checked-out connection returns to the idle pool.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-KeepClean"><code><strong class="tok-constructor">KeepClean</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><div class="doc-child-prose">Connection is completely clean and within max-idle; push directly to idle stack.</div></li><li id="k-RollbackThenKeep"><code><strong class="tok-constructor">RollbackThenKeep</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><div class="doc-child-prose">Execute ROLLBACK to clear open/aborted transaction, then retain if healthy.</div></li><li id="k-ResetThenKeep"><code><strong class="tok-constructor">ResetThenKeep</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><div class="doc-child-prose">Execute DISCARD ALL / COMRESETCONNECTION to clear session state, then retain if healthy.</div></li><li id="k-RollbackAndReset"><code><strong class="tok-constructor">RollbackAndReset</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><div class="doc-child-prose">Execute ROLLBACK followed by session reset, then retain if healthy.</div></li><li id="k-CloseConn"><code><strong class="tok-constructor">CloseConn</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><div class="doc-child-prose">Close the physical connection and release its pool capacity slot.</div></li></ul></div>
<details class="doc-instances"><summary>Instances (2)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/sql/kernel/#instances">data/sql/kernel</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/text/show/#c-Show" title="text/show.Show">Show</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/sql/kernel/#instances">data/sql/kernel</a></span></li></ul></details>
</div>
</article>

<article class="doc-entry" id="t-CheckinInput">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">CheckinInput</strong></code><span class="doc-sig-links"><a href="#t-CheckinInput" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L345" title="View source at line 345">Source</a></span></div>
<div class="doc-body">

Ergonomic domain input for `decide-checkin`.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-CheckinInput"><code><strong class="tok-constructor">CheckinInput</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinInput" title="data/sql/kernel.CheckinInput">CheckinInput</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">pool-closed</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">conn-broken</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">tx-phase</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code></li><li><code><span class="tok-variable">session-dirty</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">idle-count</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">max-idle</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-SqlPoolSpecState">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">SqlPoolSpecState</strong></code><span class="doc-sig-links"><a href="#t-SqlPoolSpecState" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Constructors</h4><ul><li id="k-SqlPoolSpecState"><code><strong class="tok-constructor">SqlPoolSpecState</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">in-use</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">idle-clean</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">completed</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">dirty-tx-in-use</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">dirty-sess-in-use</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">dirty-leaked-to-idle</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-TxEvent">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxEvent</strong></code><span class="doc-sig-links"><a href="#t-TxEvent" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L67" title="View source at line 67">Source</a></span></div>
<div class="doc-body">

Transaction, savepoint, and XA transition events.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-BeginRw"><code><strong class="tok-constructor">BeginRw</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">Begin a read-write local transaction.</div></li><li id="k-BeginRo"><code><strong class="tok-constructor">BeginRo</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">Begin a read-only local transaction.</div></li><li id="k-QueryRo"><code><strong class="tok-constructor">QueryRo</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">Execute a read-only query.</div></li><li id="k-QueryRw"><code><strong class="tok-constructor">QueryRw</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">Execute a mutating statement.</div></li><li id="k-StmtFail"><code><strong class="tok-constructor">StmtFail</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">Backend reported a statement failure inside the current transaction block.</div></li><li id="k-Savepoint"><code><strong class="tok-constructor">Savepoint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">Push a nested SAVEPOINT.</div></li><li id="k-RollbackTo"><code><strong class="tok-constructor">RollbackTo</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">ROLLBACK TO SAVEPOINT (recovers Aborted back to Active while keeping savepoint defined).</div></li><li id="k-ReleaseSavepoint"><code><strong class="tok-constructor">ReleaseSavepoint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">RELEASE SAVEPOINT (pops innermost savepoint).</div></li><li id="k-Commit"><code><strong class="tok-constructor">Commit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">COMMIT active transaction.</div></li><li id="k-Rollback"><code><strong class="tok-constructor">Rollback</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">ROLLBACK active or aborted transaction.</div></li><li id="k-XaStart"><code><strong class="tok-constructor">XaStart</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">XA START.</div></li><li id="k-XaEnd"><code><strong class="tok-constructor">XaEnd</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">XA END.</div></li><li id="k-XaPrepare"><code><strong class="tok-constructor">XaPrepare</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">XA PREPARE.</div></li><li id="k-XaCommit"><code><strong class="tok-constructor">XaCommit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">XA COMMIT.</div></li><li id="k-XaRollback"><code><strong class="tok-constructor">XaRollback</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code><div class="doc-child-prose">XA ROLLBACK.</div></li></ul></div>
<details class="doc-instances"><summary>Instances (1)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/sql/kernel/#instances">data/sql/kernel</a></span></li></ul></details>
</div>
</article>

<article class="doc-entry" id="t-TxPhase">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxPhase</strong></code><span class="doc-sig-links"><a href="#t-TxPhase" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L37" title="View source at line 37">Source</a></span></div>
<div class="doc-body">

Logical transaction and XA lifecycle phase of a database connection.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Idle"><code><strong class="tok-constructor">Idle</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><div class="doc-child-prose">Autocommit / idle outside any transaction block ('I').</div></li><li id="k-Active"><code><strong class="tok-constructor">Active</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><div class="doc-child-prose">Healthy open transaction block ('T').</div></li><li id="k-Aborted"><code><strong class="tok-constructor">Aborted</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><div class="doc-child-prose">Poisoned / aborted transaction block ('E', SQLSTATE 25P02); only rollback or savepoint recovery is legal.</div></li><li id="k-XaActive"><code><strong class="tok-constructor">XaActive</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><div class="doc-child-prose">Attached to an active XA branch (XA START).</div></li><li id="k-XaIdle"><code><strong class="tok-constructor">XaIdle</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><div class="doc-child-prose">Detached from XA branch (XA END) awaiting XA PREPARE or XA ROLLBACK.</div></li><li id="k-XaPrepared"><code><strong class="tok-constructor">XaPrepared</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><div class="doc-child-prose">Two-phase commit branch prepared (XA PREPARE / PREPARE TRANSACTION).</div></li></ul></div>
<details class="doc-instances"><summary>Instances (2)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/sql/kernel/#instances">data/sql/kernel</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/text/show/#c-Show" title="text/show.Show">Show</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/sql/kernel/#instances">data/sql/kernel</a></span></li></ul></details>
</div>
</article>

<article class="doc-entry" id="t-TxSpecState">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxSpecState</strong></code><span class="doc-sig-links"><a href="#t-TxSpecState" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L490" title="View source at line 490">Source</a></span></div>
<div class="doc-body">

Concrete transaction + nested savepoint + `'E'` error-recovery model state driven by `step-tx`.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-TxSpecState"><code><strong class="tok-constructor">TxSpecState</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxSpecState" title="data/sql/kernel.TxSpecState">TxSpecState</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">tx</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code></li><li><code><span class="tok-variable">committed</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">aborted</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">faults-left</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">ops-in-tx</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><code><span class="tok-variable">poisoned-commit-bug</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-TxState">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">TxState</strong></code><span class="doc-sig-links"><a href="#t-TxState" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L300" title="View source at line 300">Source</a></span></div>
<div class="doc-body">

Ergonomic domain transaction state wrapping the verified kernel.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-TxState"><code><strong class="tok-constructor">TxState</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">phase</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code></li><li><code><span class="tok-variable">sp-depth</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><code><span class="tok-variable">read-only</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li></ul></div>
<details class="doc-instances"><summary>Instances (1)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/sql/kernel/#instances">data/sql/kernel</a></span></li></ul></details>
</div>
</article>

<article class="doc-entry" id="t-TxKernelPod">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">TxKernelPod</strong> = <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#t-TxKernelPod" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L200" title="View source at line 200">Source</a></span></div>
<div class="doc-body">

Packed 32-bit register word (`phase | (ok << 8) | (sp_depth << 16) | (read_only << 24)`)
verified by `by bv_decide` across all `2^32` states and executable in compile-time TLA+ models.

</div>
</article>

# Values

<article class="doc-entry" id="v-abs-pool-checkout">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-pool-checkout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code><span class="doc-sig-links"><a href="#v-abs-pool-checkout" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-abs-pool-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-pool-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code><span class="doc-sig-links"><a href="#v-abs-pool-init" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-abs-pool-return">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-pool-return</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code><span class="doc-sig-links"><a href="#v-abs-pool-return" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-abs-tx-abort">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-tx-abort</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code><span class="doc-sig-links"><a href="#v-abs-tx-abort" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L471" title="View source at line 471">Source</a></span></div>
<div class="doc-body">

Abstract abort transition.

</div>
</article>

<article class="doc-entry" id="v-abs-tx-begin">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-tx-begin</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code><span class="doc-sig-links"><a href="#v-abs-tx-begin" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L457" title="View source at line 457">Source</a></span></div>
<div class="doc-body">

Abstract begin transition (bounded to 2 completed transactions for finite uncapped exploration).

</div>
</article>

<article class="doc-entry" id="v-abs-tx-commit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-tx-commit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code><span class="doc-sig-links"><a href="#v-abs-tx-commit" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L464" title="View source at line 464">Source</a></span></div>
<div class="doc-body">

Abstract commit transition.

</div>
</article>

<article class="doc-entry" id="v-abs-tx-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs-tx-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code><span class="doc-sig-links"><a href="#v-abs-tx-init" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L453" title="View source at line 453">Source</a></span></div>
<div class="doc-body">

Initial abstract transaction state.

</div>
</article>

<article class="doc-entry" id="v-action-from-code">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">action-from-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><span class="doc-sig-links"><a href="#v-action-from-code" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L127" title="View source at line 127">Source</a></span></div>
<div class="doc-body">

Decode a dense kernel verdict code into `CheckinAction`.

</div>
</article>

<article class="doc-entry" id="v-decide-checkin">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">decide-checkin</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinInput" title="data/sql/kernel.CheckinInput">CheckinInput</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code><span class="doc-sig-links"><a href="#v-decide-checkin" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L355" title="View source at line 355">Source</a></span></div>
<div class="doc-body">

Compute the required pool checkin hygiene action via `pod-checkin-action`.

</div>
</article>

<article class="doc-entry" id="v-event-to-code">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">event-to-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-event-to-code" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L176" title="View source at line 176">Source</a></span></div>
<div class="doc-body">

Encode `TxEvent` to its dense `U8` kernel tag.

</div>
</article>

<article class="doc-entry" id="v-phase-from-code">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">phase-from-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code><span class="doc-sig-links"><a href="#v-phase-from-code" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L164" title="View source at line 164">Source</a></span></div>
<div class="doc-body">

Decode a dense `U8` kernel tag to `TxPhase`.

</div>
</article>

<article class="doc-entry" id="v-phase-to-code">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">phase-to-code</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-phase-to-code" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L152" title="View source at line 152">Source</a></span></div>
<div class="doc-body">

Encode `TxPhase` to its dense `U8` kernel tag.

</div>
</article>

<article class="doc-entry" id="v-pod-checkin-action">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-checkin-action</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-pod-checkin-action" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L336" title="View source at line 336">Source</a></span></div>
<div class="doc-body">

Pure POD checkin hygiene kernel proved by `by bv_decide`.

</div>
</article>

<article class="doc-entry" id="v-pod-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-pod-init" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L214" title="View source at line 214">Source</a></span></div>
<div class="doc-body">

Initial POD transaction state (`phase = 0`, `ok = 1`, `sp = 0`, `ro = 0`).

</div>
</article>

<article class="doc-entry" id="v-pod-ok">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-ok</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-pod-ok" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L226" title="View source at line 226">Source</a></span></div>
<div class="doc-body">

Project `ok` (bits `8..15`) from `TxKernelPod`.

</div>
</article>

<article class="doc-entry" id="v-pod-phase">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-phase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-pod-phase" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L220" title="View source at line 220">Source</a></span></div>
<div class="doc-body">

Project `phase` (bits `0..7`) from `TxKernelPod`.

</div>
</article>

<article class="doc-entry" id="v-pod-read-only">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-read-only</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-pod-read-only" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L238" title="View source at line 238">Source</a></span></div>
<div class="doc-body">

Project `read-only` (bits `24..31`) from `TxKernelPod`.

</div>
</article>

<article class="doc-entry" id="v-pod-sp-depth">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-sp-depth</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-pod-sp-depth" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L232" title="View source at line 232">Source</a></span></div>
<div class="doc-body">

Project `sp-depth` (bits `16..23`) from `TxKernelPod`.

</div>
</article>

<article class="doc-entry" id="v-pod-step">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pod-step</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-pod-step" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L256" title="View source at line 256">Source</a></span></div>
<div class="doc-body">

Pure bitvector transition kernel proved directly by `by bv_decide` below.

</div>
</article>

<article class="doc-entry" id="v-pool-step-checkin">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pool-step-checkin</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code><span class="doc-sig-links"><a href="#v-pool-step-checkin" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-pool-step-checkout">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pool-step-checkout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code><span class="doc-sig-links"><a href="#v-pool-step-checkout" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-pool-step-dirty-sess">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pool-step-dirty-sess</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code><span class="doc-sig-links"><a href="#v-pool-step-dirty-sess" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-pool-step-dirty-tx">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pool-step-dirty-tx</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code><span class="doc-sig-links"><a href="#v-pool-step-dirty-tx" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-sql-pool-spec-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sql-pool-spec-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a></code><span class="doc-sig-links"><a href="#v-sql-pool-spec-init" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-sql-pool-view">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sql-pool-view</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsPoolModelState" title="data/sql/kernel/pool-spec.AbsPoolModelState">AbsPoolModelState</a></code><span class="doc-sig-links"><a href="#v-sql-pool-view" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-sql-tx-spec-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sql-tx-spec-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxSpecState" title="data/sql/kernel.TxSpecState">TxSpecState</a></code><span class="doc-sig-links"><a href="#v-sql-tx-spec-init" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L500" title="View source at line 500">Source</a></span></div>
<div class="doc-body">

Initial concrete transaction specification state.

</div>
</article>

<article class="doc-entry" id="v-sql-tx-view">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sql-tx-view</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxSpecState" title="data/sql/kernel.TxSpecState">TxSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-AbsTxModelState" title="data/sql/kernel.AbsTxModelState">AbsTxModelState</a></code><span class="doc-sig-links"><a href="#v-sql-tx-view" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L512" title="View source at line 512">Source</a></span></div>
<div class="doc-body">

Abstraction projection onto `AbstractAtomicTx`.

</div>
</article>

<article class="doc-entry" id="v-sqlPoolCheckoutsDrain">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sqlPoolCheckoutsDrain</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-sqlPoolCheckoutsDrain" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-sqlPoolHygieneSafety">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sqlPoolHygieneSafety</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-SqlPoolSpecState" title="data/sql/kernel/pool-spec.SqlPoolSpecState">SqlPoolSpecState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-sqlPoolHygieneSafety" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/" title="View source">Source</a></span></div>
</article>

<article class="doc-entry" id="v-step-tx">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">step-tx</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code><span class="doc-sig-links"><a href="#v-step-tx" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L319" title="View source at line 319">Source</a></span></div>
<div class="doc-body">

Step `TxState` on `TxEvent` directly through `pod-step`, returning `None` when forbidden.

</div>
</article>

<article class="doc-entry" id="v-tx-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">tx-init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code><span class="doc-sig-links"><a href="#v-tx-init" title="Permalink">#</a><a href="/packages/stdlib/data/sql/kernel/source/#L315" title="View source at line 315">Source</a></span></div>
<div class="doc-body">

Initial idle `TxState`.

</div>
</article>

# Instances

Exported checked instances declared in this module. For law checking, see [rewrites and optimization](../../../reference/12-rewrites-and-optimization.md).

<ul class="doc-module-instances">
<li id="i-_inst_100_1"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxEvent" title="data/sql/kernel.TxEvent">TxEvent</a></code> <span class="doc-inst-meta">Implicit · <code>data/sql/kernel._inst_100_1</code></span><div class="doc-child-prose">Structural equality for TxEvent.</div></li>
<li id="i-_inst_136_1"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code> <span class="doc-inst-meta">Implicit · <code>data/sql/kernel._inst_136_1</code></span><div class="doc-child-prose">Structural equality for CheckinAction.</div></li>
<li id="i-_inst_141_1"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/text/show/#c-Show" title="text/show.Show">Show</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-CheckinAction" title="data/sql/kernel.CheckinAction">CheckinAction</a></code> <span class="doc-inst-meta">Implicit · <code>data/sql/kernel._inst_141_1</code></span><div class="doc-child-prose">Diagnostic rendering for CheckinAction.</div></li>
<li id="i-_inst_307_1"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxState" title="data/sql/kernel.TxState">TxState</a></code> <span class="doc-inst-meta">Implicit · <code>data/sql/kernel._inst_307_1</code></span><div class="doc-child-prose">Structural equality for TxState.</div></li>
<li id="i-_inst_52_1"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code> <span class="doc-inst-meta">Implicit · <code>data/sql/kernel._inst_52_1</code></span><div class="doc-child-prose">Structural equality for TxPhase.</div></li>
<li id="i-_inst_57_1"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/text/show/#c-Show" title="text/show.Show">Show</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/sql/kernel/#t-TxPhase" title="data/sql/kernel.TxPhase">TxPhase</a></code> <span class="doc-inst-meta">Implicit · <code>data/sql/kernel._inst_57_1</code></span><div class="doc-child-prose">Diagnostic rendering for TxPhase.</div></li>
</ul>
