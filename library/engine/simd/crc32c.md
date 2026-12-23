# engine/simd/crc32c

Zero-allocation (`#[no-alloc]`) hardware-accelerated Castagnoli CRC32C (RFC 3720, reflected polynomial `0x82F63B78`) built over LRAT-verified `prim/simd-ext/hw-crc32c-u64`, `hw-crc32c-u32`, and `hw-crc32c-u8`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import engine/simd/crc32c</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/engine/simd/crc32c/source/">View source</a><a href="/packages/search/?q=%2Bengine/simd/crc32c">Search module</a><a href="/reference-sources/engine/simd/crc32c.cinch" download="crc32c.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../../data/bool.md), [data/bytes](../../data/bytes.md), [data/machine](../../data/machine.md), [data/nat](../../data/nat.md), [data/wide](../../data/wide.md), [prim/atomic](../../prim/atomic.md), [prim/simd-ext](../../prim/simd-ext.md).

<details class="doc-notes"><summary>Module notes</summary>

Zero-allocation (`#[no-alloc]`) hardware-accelerated Castagnoli CRC32C
(RFC 3720, reflected polynomial `0x82F63B78`) built over LRAT-verified
`Prim.SimdExt.hw-crc32c-u64`, `hw-crc32c-u32`, and `hw-crc32c-u8`.

Supports both bounds-checked `Bytes` buffers and raw 4 KiB-aligned `O_DIRECT`
DMA pages (`Store.Wal`), plus zero-allocation GF(2) polynomial-ring combine
(`crc32c-combine`) for parallel and segmented checksums.

</details>

<details class="doc-synopsis" open><summary>Synopsis (7 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-bytes">bytes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-combine">combine</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">combine</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-copy-update-dma">copy-update-dma</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">copy-update-dma</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-finish">finish</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">finish</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-init">init</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-update-bytes">update-bytes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">update-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-update-dma">update-dma</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">update-dma</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-bytes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-bytes" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L293" title="View source at line 293">Source</a></span></div>
<div class="doc-body">

Compute the finalized Castagnoli CRC32C checksum of an entire `Bytes` buffer.

</div>
</article>

<article class="doc-entry" id="v-combine">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">combine</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-combine" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L79" title="View source at line 79">Source</a></span></div>
<div class="doc-body">

Combine two finalized Castagnoli CRC32C checksums `crc1 = crc32c(A)` and
`crc2 = crc32c(B)` where `len2 = bytes-len(B)`, yielding `crc32c(A ++ B)`.
Uses zero-allocation GF(2) repeated squaring over `x^8 mod P(x)` (`0x00800000`).

</div>
</article>

<article class="doc-entry" id="v-copy-update-dma">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">copy-update-dma</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-copy-update-dma" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L888" title="View source at line 888">Source</a></span></div>
<div class="doc-body">

Fused single-pass DMA copy (`src[0..len) -> dst[0..len)`) and Castagnoli
CRC32C update for non-overlapping buffers (falls back to `crc32c-update-dma`
when `dst == src`). Stores execute in parallel with hybrid `hw-crc32c-u64` +
`clmul-u64` (or 3-way `hw-crc32c-u64` in baseline mode), eliminating the
second L1 cache read pass in WAL framing.

</div>
</article>

<article class="doc-entry" id="v-finish">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">finish</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-finish" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L35" title="View source at line 35">Source</a></span></div>
<div class="doc-body">

Finalize a running Castagnoli CRC32C accumulator by XORing with `0xFFFFFFFF`.

</div>
</article>

<article class="doc-entry" id="v-init">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">init</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-init" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L29" title="View source at line 29">Source</a></span></div>
<div class="doc-body">

Initial Castagnoli CRC32C running accumulator (`0xFFFFFFFF`).

</div>
</article>

<article class="doc-entry" id="v-update-bytes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">update-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-update-bytes" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L266" title="View source at line 266">Source</a></span></div>
<div class="doc-body">

Update a running Castagnoli CRC32C accumulator over `b[off..off+len)`
(clamped to `bytes-len b`) using 3-way interleaved hardware `hw-crc32c-u64`
with O(1) GF(2) combine + 32B/8B/4B/1B tail.

</div>
</article>

<article class="doc-entry" id="v-update-dma">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">update-dma</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-update-dma" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/crc32c/source/#L553" title="View source at line 553">Source</a></span></div>
<div class="doc-body">

Update a running Castagnoli CRC32C accumulator over `len` raw DMA bytes at `addr`
using hybrid 3-way `hw-crc32c-u64` + 2-lane `clmul-u64` (4096B) / 4-way & 3-way
interleaved `hw-crc32c-u64` + O(1) GF(2) combine.

</div>
</article>
