# data/vector/kernel

Pure O(1) `#[inline(always)]` `#[no-alloc]` radix, relative-indexing, double-ended buffer, and RRB balance kernel shared by `data/vector` and its `by bv_decide` formal verification suite.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/vector/kernel</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/vector/kernel/source/">View source</a><a href="/packages/search/?q=%2Bdata/vector/kernel">Search module</a><a href="/reference-sources/data/vector/kernel.cinch" download="kernel.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/arithmetic](../../algebra/arithmetic.md), [data/machine](../machine.md), [data/nat](../nat.md), [relation/ord](../../relation/ord.md).

<details class="doc-notes"><summary>Module notes</summary>

Pure O(1) `#[inline(always)]` `#[no-alloc]` radix, relative-indexing,
double-ended buffer, and RRB balance kernel shared by `Data.Vector` and its
`by bv_decide` formal verification suite.

##### Branching & Memory Layout

Branching factor `B = 32` (5 bits per level):
  - A 32-word `KIND_ARRAY` block is 280 bytes, fitting cleanly inside
    `small.rs`'s `MAX_SMALL = 512` lock-free thread-local slab pages.
  - Depth 1 (`SmallLeaf`): up to 32 elements (1 deref, contiguous).
  - Depth 2: up to 1,024 elements.
  - Depth 3: up to 32,768 elements.
  - Depth 4: up to 1,048,576 elements.

##### Double-Ended Lazy Nullable Buffers (`OptBuf a`, `NoBuf` = NULL `0`)

  - Back buffer (`tail`, `0 <= tlen <= 32`): left-aligned at `[0 .. tlen)`.
  - Front buffer (`head`, `0 <= hlen <= 32`): right-aligned at `[32 - hlen .. 32)`.
    Prepend writes `31 - hlen` in O(1); pop-front reads `32 - hlen` in O(1);
    when `hlen == 32`, `head[0..32)` is already left-aligned as a full tree Leaf.

</details>

<details class="doc-synopsis" open><summary>Synopsis (17 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-vec-bits">vec-bits</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-bits</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-branch">vec-branch</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-branch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-child-capacity">vec-child-capacity</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-child-capacity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-dense-capacity">vec-dense-capacity</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-dense-capacity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-dense-slot">vec-dense-slot</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-dense-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-dense-sub-index">vec-dense-sub-index</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-dense-sub-index</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-grown-leaf-cap">vec-grown-leaf-cap</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-grown-leaf-cap</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-head-first-slot">vec-head-first-slot</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-head-first-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-head-prepend-slot">vec-head-prepend-slot</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-head-prepend-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-head-slot">vec-head-slot</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-head-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-mask">vec-mask</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-mask</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-relaxed-sub-index">vec-relaxed-sub-index</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-relaxed-sub-index</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-split-midpoint">vec-split-midpoint</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-split-midpoint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-tree-end">vec-tree-end</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-tree-end</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-tree-index">vec-tree-index</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-tree-index</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-tree-len">vec-tree-len</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-tree-len</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-vec-tree-mid-len">vec-tree-mid-len</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">vec-tree-mid-len</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-vec-bits">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-bits</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-bits" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L37" title="View source at line 37">Source</a></span></div>
</article>

<article class="doc-entry" id="v-vec-branch">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-branch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-branch" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L42" title="View source at line 42">Source</a></span></div>
</article>

<article class="doc-entry" id="v-vec-child-capacity">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-child-capacity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-child-capacity" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L54" title="View source at line 54">Source</a></span></div>
<div class="doc-body">

Maximum elements stored under a single child of a node at `shift`
(`shift == 5` => each child is a leaf of up to 32 elements).

</div>
</article>

<article class="doc-entry" id="v-vec-dense-capacity">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-dense-capacity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-dense-capacity" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L60" title="View source at line 60">Source</a></span></div>
<div class="doc-body">

Maximum elements stored in a full dense node at `shift` (`32 << shift`).

</div>
</article>

<article class="doc-entry" id="v-vec-dense-slot">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-dense-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-dense-slot" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L67" title="View source at line 67">Source</a></span></div>
<div class="doc-body">

Child slot index for `idx` inside a dense node at `shift`:
`(idx >> shift) & 31`.

</div>
</article>

<article class="doc-entry" id="v-vec-dense-sub-index">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-dense-sub-index</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-dense-sub-index" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L74" title="View source at line 74">Source</a></span></div>
<div class="doc-body">

Relative index passed down into child `vec-dense-slot shift idx`:
`idx & ((1 << shift) - 1)`.

</div>
</article>

<article class="doc-entry" id="v-vec-grown-leaf-cap">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-grown-leaf-cap</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-grown-leaf-cap" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L82" title="View source at line 82">Source</a></span></div>
<div class="doc-body">

Capacity growth schedule for a SmallLeaf (`4 -> 8 -> 16 -> 32`, capped at 32,
overflow-safe across all 2^64 `U64` inputs).

</div>
</article>

<article class="doc-entry" id="v-vec-head-first-slot">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-head-first-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-head-first-slot" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L112" title="View source at line 112">Source</a></span></div>
<div class="doc-body">

Starting slot of a right-aligned front buffer of length `hlen` (`1 <= hlen <= 32`):
`32 - hlen`.

</div>
</article>

<article class="doc-entry" id="v-vec-head-prepend-slot">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-head-prepend-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-head-prepend-slot" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L126" title="View source at line 126">Source</a></span></div>
<div class="doc-body">

Physical slot written by `prepend` into a right-aligned front buffer of
current length `hlen < 32`: `31 - hlen`.

</div>
</article>

<article class="doc-entry" id="v-vec-head-slot">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-head-slot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-head-slot" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L119" title="View source at line 119">Source</a></span></div>
<div class="doc-body">

Physical slot in a right-aligned front buffer of length `hlen` for logical
index `i < hlen`: `(32 - hlen) + i`.

</div>
</article>

<article class="doc-entry" id="v-vec-mask">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-mask</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-mask" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L47" title="View source at line 47">Source</a></span></div>
</article>

<article class="doc-entry" id="v-vec-relaxed-sub-index">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-relaxed-sub-index</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-relaxed-sub-index" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L99" title="View source at line 99">Source</a></span></div>
<div class="doc-body">

Relative index inside a relaxed child given the previous slot's cumulative
size (`0` when `slot == 0`).

</div>
</article>

<article class="doc-entry" id="v-vec-split-midpoint">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-split-midpoint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-split-midpoint" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L92" title="View source at line 92">Source</a></span></div>
<div class="doc-body">

Balanced split point for two overflowing RRB branches of total child count
`total` (`33 <= total <= 64`): keeps both halves in `[16, 32]`.

</div>
</article>

<article class="doc-entry" id="v-vec-tree-end">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-tree-end</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-tree-end" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L132" title="View source at line 132">Source</a></span></div>
<div class="doc-body">

Logical index where the right-end tail buffer begins (`total - tlen`).

</div>
</article>

<article class="doc-entry" id="v-vec-tree-index">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-tree-index</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-tree-index" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L146" title="View source at line 146">Source</a></span></div>
<div class="doc-body">

Tree-relative index for logical index `i` (`hlen <= i < total - tlen`):
`i - hlen`.

</div>
</article>

<article class="doc-entry" id="v-vec-tree-len">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-tree-len</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-tree-len" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L105" title="View source at line 105">Source</a></span></div>
<div class="doc-body">

Number of elements before the right-end tail buffer (`total - tail-len`).

</div>
</article>

<article class="doc-entry" id="v-vec-tree-mid-len">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">vec-tree-mid-len</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-vec-tree-mid-len" title="Permalink">#</a><a href="/packages/stdlib/data/vector/kernel/source/#L139" title="View source at line 139">Source</a></span></div>
<div class="doc-body">

Number of elements stored strictly inside the middle RRB tree:
`total - hlen - tlen`.

</div>
</article>
