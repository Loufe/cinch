# engine/simd/mask

Zero-allocation (`#[no-alloc]`) 128-bit SIMD WebSocket (RFC 6455) in-place payload masking kernels over both `Bytes` buffers and raw DMA slabs.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import engine/simd/mask</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/engine/simd/mask/source/">View source</a><a href="/packages/search/?q=%2Bengine/simd/mask">Search module</a><a href="/reference-sources/engine/simd/mask.cinch" download="mask.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../../data/bool.md), [data/bytes](../../data/bytes.md), [data/machine](../../data/machine.md), [data/nat](../../data/nat.md), [data/wide](../../data/wide.md), [prim/atomic](../../prim/atomic.md), [prim/simd-ext](../../prim/simd-ext.md), [prim/wide](../../prim/wide.md).

<details class="doc-notes"><summary>Module notes</summary>

Zero-allocation (`#[no-alloc]`) 128-bit SIMD WebSocket (RFC 6455) in-place
payload masking kernels over both `Bytes` buffers and raw DMA slabs.

Replicates the 4-byte masking key across all 16 lanes of a `U128` via
`simd-u32x4-splat`, XORs 16 bytes per iteration using unaligned 128-bit
loads/stores (`bytes-load-u128-at`/`bytes-store-u128-at` and
`raw-load-u128`/`raw-store-u128`), and finishes any `< 16`-byte tail with
4-byte + 1-byte XORs. Supports arbitrary chunk phase rotation via
`ws-mask-rotate`.

</details>

<details class="doc-synopsis" open><summary>Synopsis (5 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-ws-bytes-in-place">ws-bytes-in-place</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ws-bytes-in-place</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-ws-bytes-in-place-at-phase">ws-bytes-in-place-at-phase</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ws-bytes-in-place-at-phase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-ws-dma-in-place">ws-dma-in-place</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ws-dma-in-place</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-ws-dma-in-place-at-phase">ws-dma-in-place-at-phase</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ws-dma-in-place-at-phase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-ws-rotate">ws-rotate</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ws-rotate</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-ws-bytes-in-place">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ws-bytes-in-place</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-ws-bytes-in-place" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/mask/source/#L93" title="View source at line 93">Source</a></span></div>
<div class="doc-body">

Mask/unmask `b[off..off+len)` (clamped to `bytes-len b`) in place with the
little-endian 4-byte WebSocket `mask`. Involution: applying twice restores `b`.

</div>
</article>

<article class="doc-entry" id="v-ws-bytes-in-place-at-phase">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ws-bytes-in-place-at-phase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-ws-bytes-in-place-at-phase" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/mask/source/#L115" title="View source at line 115">Source</a></span></div>
<div class="doc-body">

Phase-aware streaming variant: rotates `mask` by `phase`, masks `b[off..off+len)`
in place, and returns the rotated mask key ready for the next contiguous chunk.

</div>
</article>

<article class="doc-entry" id="v-ws-dma-in-place">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ws-dma-in-place</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-ws-dma-in-place" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/mask/source/#L211" title="View source at line 211">Source</a></span></div>
<div class="doc-body">

Mask/unmask `len` raw DMA bytes at `addr` in place with the little-endian
4-byte WebSocket `mask`. Involution: applying twice restores memory contents.
Dispatches large buffers to wide ISA kernels (SME `>= 16 KiB` to amortize
`smstart`/`smstop` coherency; SVE/AVX-512/AVX2 `>= 256 B`), uses 8x unrolled
128B SIMD cache-line loops for medium buffers, and keeps the 16B + 4B + 1B
tail intact for small buffers and baseline CPUs.

</div>
</article>

<article class="doc-entry" id="v-ws-dma-in-place-at-phase">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ws-dma-in-place-at-phase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-ws-dma-in-place-at-phase" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/mask/source/#L238" title="View source at line 238">Source</a></span></div>
<div class="doc-body">

Phase-aware DMA variant: rotates `mask` by `phase`, masks `len` bytes at `addr`
in place, and returns the rotated mask key ready for the next contiguous chunk.

</div>
</article>

<article class="doc-entry" id="v-ws-rotate">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ws-rotate</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-ws-rotate" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/mask/source/#L32" title="View source at line 32">Source</a></span></div>
<div class="doc-body">

Rotate a little-endian 4-byte WebSocket masking key `[m0, m1, m2, m3]` by
`advance` bytes so streaming/chunked masking preserves exact RFC 6455 key phase:
`m'[i] = m[(i + advance) mod 4]`.

</div>
</article>
