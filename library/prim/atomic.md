# prim/atomic

Inline LLVM atomic operations, memory fences, CPU spin-wait hints, cache prefetch instructions, and raw DMA/shared-memory loads and stores over raw 64-bit byte addresses.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import prim/atomic</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/prim/atomic/source/">View source</a><a href="/packages/search/?q=%2Bprim/atomic">Search module</a><a href="/reference-sources/prim/atomic.cinch" download="atomic.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/machine](../data/machine.md), [prim/wide](wide.md).

<details class="doc-notes"><summary>Module notes</summary>

Inline LLVM atomic operations, memory fences, CPU spin-wait hints,
cache prefetch instructions, and raw DMA/shared-memory loads and stores
over raw 64-bit byte addresses.

Every `unsafe llvm` primitive conforms to `mem_contract` rules:
  * Explicit `align 8` on every 64-bit atomic load, store, CAS, and RMW.
  * Valid LLVM LangRef memory orderings (`monotonic`, `acquire`, `release`,
    `acq_rel`, `seq_cst`) with `strength(failure) <= strength(success)` on
    `cmpxchg` and non-monotonic fences.
  * Explicit `{MVar}` effect row on every operation (never pure `->{}`).

Intended for lock-free SPSC/MPSC/MPMC ring buffers, LMAX Disruptor cursors,
shared-memory IPC, and 4 KiB-aligned DMA slabs allocated via
`cinch_engine_dma_alloc` or raw `Bytes` buffers.

</details>

<details class="doc-synopsis"><summary>Synopsis (38 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-cas-acqrel-i64">cas-acqrel-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cas-acqrel-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-cas-acqrel-u64">cas-acqrel-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cas-acqrel-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-cas-seqcst-i64">cas-seqcst-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cas-seqcst-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-cas-seqcst-u64">cas-seqcst-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cas-seqcst-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-cpu-pause">cpu-pause</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cpu-pause</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-fence-acquire">fence-acquire</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fence-acquire</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-fence-release">fence-release</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fence-release</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-fence-seqcst">fence-seqcst</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fence-seqcst</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-fetch-add-acqrel-i64">fetch-add-acqrel-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fetch-add-acqrel-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-fetch-add-acqrel-u64">fetch-add-acqrel-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fetch-add-acqrel-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-fetch-add-relaxed-i64">fetch-add-relaxed-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fetch-add-relaxed-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-fetch-add-relaxed-u64">fetch-add-relaxed-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fetch-add-relaxed-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-load-acquire-i64">load-acquire-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">load-acquire-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-load-acquire-u64">load-acquire-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">load-acquire-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-load-relaxed-i64">load-relaxed-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">load-relaxed-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-load-relaxed-u64">load-relaxed-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">load-relaxed-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-load-seqcst-i64">load-seqcst-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">load-seqcst-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-load-seqcst-u64">load-seqcst-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">load-seqcst-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-prefetch-read">prefetch-read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">prefetch-read</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-prefetch-write">prefetch-write</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">prefetch-write</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-raw-load-i64">raw-load-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-load-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-raw-load-u128">raw-load-u128</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-load-u128</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li><li><a class="syn-name" href="#v-raw-load-u32">raw-load-u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-load-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-raw-load-u64">raw-load-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-load-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-raw-load-u8">raw-load-u8</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-load-u8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code></li><li><a class="syn-name" href="#v-raw-store-i64">raw-store-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-store-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-raw-store-u128">raw-store-u128</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-store-u128</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-raw-store-u32">raw-store-u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-store-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-raw-store-u64">raw-store-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-store-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-raw-store-u8">raw-store-u8</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raw-store-u8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-store-relaxed-i64">store-relaxed-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">store-relaxed-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-store-relaxed-u64">store-relaxed-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">store-relaxed-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-store-release-i64">store-release-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">store-release-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-store-release-u64">store-release-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">store-release-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-store-seqcst-i64">store-seqcst-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">store-seqcst-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-store-seqcst-u64">store-seqcst-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">store-seqcst-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-swap-acqrel-i64">swap-acqrel-i64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">swap-acqrel-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-swap-acqrel-u64">swap-acqrel-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">swap-acqrel-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-cas-acqrel-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cas-acqrel-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-cas-acqrel-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L100" title="View source at line 100">Source</a></span></div>
<div class="doc-body">

Strong atomic compare-and-exchange (`acq_rel` success, `acquire` failure).
Returns `True` if `*addr == expected` and `desired` was stored.
Uses single-instruction ARMv8.1 LSE `casal` when `ArmLse` is available.

</div>
</article>

<article class="doc-entry" id="v-cas-acqrel-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cas-acqrel-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-cas-acqrel-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L380" title="View source at line 380">Source</a></span></div>
<div class="doc-body">

Strong atomic `U64` compare-and-exchange (`acq_rel` success, `acquire` failure).

</div>
</article>

<article class="doc-entry" id="v-cas-seqcst-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cas-seqcst-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-cas-seqcst-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L119" title="View source at line 119">Source</a></span></div>
<div class="doc-body">

Strong atomic compare-and-exchange (`seq_cst` success and failure).
Returns `True` if `*addr == expected` and `desired` was stored.
Uses single-instruction ARMv8.1 LSE `casal` when `ArmLse` is available.

</div>
</article>

<article class="doc-entry" id="v-cas-seqcst-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cas-seqcst-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-cas-seqcst-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L385" title="View source at line 385">Source</a></span></div>
<div class="doc-body">

Strong atomic `U64` compare-and-exchange (`seq_cst` success and failure).

</div>
</article>

<article class="doc-entry" id="v-cpu-pause">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cpu-pause</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-cpu-pause" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L314" title="View source at line 314">Source</a></span></div>
<div class="doc-body">

Emit a CPU spin-wait pause hint (`pause` on x86_64, `yield` on aarch64,
portable no-op fallback).

</div>
</article>

<article class="doc-entry" id="v-fence-acquire">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fence-acquire</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-fence-acquire" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L200" title="View source at line 200">Source</a></span></div>
<div class="doc-body">

Hardware/compiler `acquire` memory fence.

</div>
</article>

<article class="doc-entry" id="v-fence-release">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fence-release</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-fence-release" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L204" title="View source at line 204">Source</a></span></div>
<div class="doc-body">

Hardware/compiler `release` memory fence.

</div>
</article>

<article class="doc-entry" id="v-fence-seqcst">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fence-seqcst</strong>: [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-fence-seqcst" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L208" title="View source at line 208">Source</a></span></div>
<div class="doc-body">

Hardware/compiler `seq_cst` memory fence.

</div>
</article>

<article class="doc-entry" id="v-fetch-add-acqrel-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fetch-add-acqrel-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-fetch-add-acqrel-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L137" title="View source at line 137">Source</a></span></div>
<div class="doc-body">

Atomic fetch-and-add (`acq_rel`), returning the previous value.
Uses single-instruction ARMv8.1 LSE `ldaddal` when `ArmLse` is available.

</div>
</article>

<article class="doc-entry" id="v-fetch-add-acqrel-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fetch-add-acqrel-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-fetch-add-acqrel-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L390" title="View source at line 390">Source</a></span></div>
<div class="doc-body">

Atomic `U64` wrapping fetch-and-add (`acq_rel`), returning the previous value.

</div>
</article>

<article class="doc-entry" id="v-fetch-add-relaxed-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fetch-add-relaxed-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-fetch-add-relaxed-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L151" title="View source at line 151">Source</a></span></div>
<div class="doc-body">

Atomic fetch-and-add (`monotonic`), returning the previous value.
Uses single-instruction ARMv8.1 LSE `ldadd` when `ArmLse` is available.

</div>
</article>

<article class="doc-entry" id="v-fetch-add-relaxed-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fetch-add-relaxed-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-fetch-add-relaxed-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L395" title="View source at line 395">Source</a></span></div>
<div class="doc-body">

Atomic `U64` wrapping fetch-and-add (`monotonic`), returning the previous value.

</div>
</article>

<article class="doc-entry" id="v-load-acquire-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">load-acquire-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-load-acquire-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L50" title="View source at line 50">Source</a></span></div>
<div class="doc-body">

Atomic 64-bit load with `acquire` ordering.

</div>
</article>

<article class="doc-entry" id="v-load-acquire-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">load-acquire-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-load-acquire-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L360" title="View source at line 360">Source</a></span></div>
<div class="doc-body">

Atomic `U64` load with `acquire` ordering.

</div>
</article>

<article class="doc-entry" id="v-load-relaxed-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">load-relaxed-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-load-relaxed-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L42" title="View source at line 42">Source</a></span></div>
<div class="doc-body">

Atomic 64-bit load with relaxed (`monotonic`) ordering.

</div>
</article>

<article class="doc-entry" id="v-load-relaxed-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">load-relaxed-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-load-relaxed-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L356" title="View source at line 356">Source</a></span></div>
<div class="doc-body">

Atomic `U64` load with relaxed (`monotonic`) ordering.

</div>
</article>

<article class="doc-entry" id="v-load-seqcst-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">load-seqcst-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-load-seqcst-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L58" title="View source at line 58">Source</a></span></div>
<div class="doc-body">

Atomic 64-bit load with `seq_cst` ordering.

</div>
</article>

<article class="doc-entry" id="v-load-seqcst-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">load-seqcst-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-load-seqcst-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L364" title="View source at line 364">Source</a></span></div>
<div class="doc-body">

Atomic `U64` load with `seq_cst` ordering.

</div>
</article>

<article class="doc-entry" id="v-prefetch-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">prefetch-read</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-prefetch-read" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L319" title="View source at line 319">Source</a></span></div>
<div class="doc-body">

Prefetch cache line at `addr` for upcoming reads (`prefetcht0` on x86_64,
`prfm pldl1keep` on aarch64, portable no-op fallback).

</div>
</article>

<article class="doc-entry" id="v-prefetch-write">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">prefetch-write</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-prefetch-write" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L336" title="View source at line 336">Source</a></span></div>
<div class="doc-body">

Prefetch cache line at `addr` for upcoming writes (`prefetchw` on x86_64,
`prfm pstl1keep` on aarch64, portable no-op fallback).

</div>
</article>

<article class="doc-entry" id="v-raw-load-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-load-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-raw-load-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L216" title="View source at line 216">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 64-bit signed load from `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-load-u128">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-load-u128</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-raw-load-u128" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L280" title="View source at line 280">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 128-bit unsigned load from `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-load-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-load-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-raw-load-u32" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L248" title="View source at line 248">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 32-bit unsigned load from `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-load-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-load-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-raw-load-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L264" title="View source at line 264">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 64-bit unsigned load from `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-load-u8">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-load-u8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a></code><span class="doc-sig-links"><a href="#v-raw-load-u8" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L232" title="View source at line 232">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 8-bit unsigned load from `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-store-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-store-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-raw-store-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L224" title="View source at line 224">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 64-bit signed store to `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-store-u128">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-store-u128</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-raw-store-u128" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L288" title="View source at line 288">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 128-bit unsigned store to `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-store-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-store-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-raw-store-u32" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L256" title="View source at line 256">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 32-bit unsigned store to `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-store-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-store-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-raw-store-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L272" title="View source at line 272">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 64-bit unsigned store to `addr`.

</div>
</article>

<article class="doc-entry" id="v-raw-store-u8">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raw-store-u8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-raw-store-u8" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L240" title="View source at line 240">Source</a></span></div>
<div class="doc-body">

Non-atomic raw 8-bit unsigned store to `addr`.

</div>
</article>

<article class="doc-entry" id="v-store-relaxed-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">store-relaxed-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-store-relaxed-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L70" title="View source at line 70">Source</a></span></div>
<div class="doc-body">

Atomic 64-bit store with relaxed (`monotonic`) ordering.

</div>
</article>

<article class="doc-entry" id="v-store-relaxed-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">store-relaxed-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-store-relaxed-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L368" title="View source at line 368">Source</a></span></div>
<div class="doc-body">

Atomic `U64` store with relaxed (`monotonic`) ordering.

</div>
</article>

<article class="doc-entry" id="v-store-release-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">store-release-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-store-release-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L78" title="View source at line 78">Source</a></span></div>
<div class="doc-body">

Atomic 64-bit store with `release` ordering.

</div>
</article>

<article class="doc-entry" id="v-store-release-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">store-release-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-store-release-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L372" title="View source at line 372">Source</a></span></div>
<div class="doc-body">

Atomic `U64` store with `release` ordering.

</div>
</article>

<article class="doc-entry" id="v-store-seqcst-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">store-seqcst-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-store-seqcst-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L86" title="View source at line 86">Source</a></span></div>
<div class="doc-body">

Atomic 64-bit store with `seq_cst` ordering.

</div>
</article>

<article class="doc-entry" id="v-store-seqcst-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">store-seqcst-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-store-seqcst-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L376" title="View source at line 376">Source</a></span></div>
<div class="doc-body">

Atomic `U64` store with `seq_cst` ordering.

</div>
</article>

<article class="doc-entry" id="v-swap-acqrel-i64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">swap-acqrel-i64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-swap-acqrel-i64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L165" title="View source at line 165">Source</a></span></div>
<div class="doc-body">

Atomic swap (`acq_rel`), returning the previous value.
Uses single-instruction ARMv8.1 LSE `swpal` when `ArmLse` is available.

</div>
</article>

<article class="doc-entry" id="v-swap-acqrel-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">swap-acqrel-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-swap-acqrel-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/atomic/source/#L400" title="View source at line 400">Source</a></span></div>
<div class="doc-body">

Atomic `U64` swap (`acq_rel`), returning the previous value.

</div>
</article>
