# engine/simd/scan

Zero-allocation (`#[no-alloc]`) 128-bit SIMD byte, CRLF, RFC 9110 HTTP token / field-value, and ASCII case-insensitive scanning kernels.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import engine/simd/scan</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/engine/simd/scan/source/">View source</a><a href="/packages/search/?q=%2Bengine/simd/scan">Search module</a><a href="/reference-sources/engine/simd/scan.cinch" download="scan.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../../data/bool.md), [data/bytes](../../data/bytes.md), [data/machine](../../data/machine.md), [data/nat](../../data/nat.md), [data/option](../../data/option.md), [data/wide](../../data/wide.md), [prim/atomic](../../prim/atomic.md), [prim/simd-ext](../../prim/simd-ext.md).

<details class="doc-notes"><summary>Module notes</summary>

Zero-allocation (`#[no-alloc]`) 128-bit SIMD byte, CRLF, RFC 9110 HTTP
token / field-value, and ASCII case-insensitive scanning kernels.

Both `Bytes` and raw DMA (`I64` address) entry points share the exact same
verified 16-byte `U128` SIMD lane classifiers built over `Prim.Wide` and
LRAT-certified `Prim.SimdExt` (`simd-u8x16-shuffle`, `simd-u8x16-or`,
`simd-u8x16-not`).

</details>

<details class="doc-synopsis" open><summary>Synopsis (15 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-ascii-eq-nocase">ascii-eq-nocase</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ascii-eq-nocase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-ascii-eq-nocase16">ascii-eq-nocase16</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">ascii-eq-nocase16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-dma-ascii-eq-nocase">dma-ascii-eq-nocase</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">dma-ascii-eq-nocase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-dma-field-value">dma-field-value</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">dma-field-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code></li><li><a class="syn-name" href="#v-dma-find-byte">dma-find-byte</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">dma-find-byte</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code></li><li><a class="syn-name" href="#v-dma-find-crlf">dma-find-crlf</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">dma-find-crlf</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code></li><li><a class="syn-name" href="#v-dma-http-token">dma-http-token</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">dma-http-token</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-find-byte">find-byte</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">find-byte</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-find-crlf">find-crlf</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">find-crlf</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-mask-any-of4">mask-any-of4</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mask-any-of4</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-mask-eq-byte">mask-eq-byte</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mask-eq-byte</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-mask-field-value-invalid">mask-field-value-invalid</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mask-field-value-invalid</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-mask-http-tchar-invalid">mask-http-tchar-invalid</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mask-http-tchar-invalid</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-scan-field-value">scan-field-value</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">scan-field-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code></li><li><a class="syn-name" href="#v-scan-http-token">scan-http-token</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">scan-http-token</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-ascii-eq-nocase">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ascii-eq-nocase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-ascii-eq-nocase" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L414" title="View source at line 414">Source</a></span></div>
<div class="doc-body">

Compare `len` bytes of `a[a-off..a-off+len)` and `b[b-off..b-off+len)` using
ASCII case-insensitive equality (`A..Z` == `a..z`). Returns `False` if either slice
exceeds its buffer length.

</div>
</article>

<article class="doc-entry" id="v-ascii-eq-nocase16">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">ascii-eq-nocase16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-ascii-eq-nocase16" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L111" title="View source at line 111">Source</a></span></div>
<div class="doc-body">

Branchless 16-byte ASCII case-insensitive equality (`A..Z` folded to `a..z`).

</div>
</article>

<article class="doc-entry" id="v-dma-ascii-eq-nocase">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">dma-ascii-eq-nocase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-dma-ascii-eq-nocase" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L660" title="View source at line 660">Source</a></span></div>
<div class="doc-body">

Compare `len` bytes at `a-base + a-off` and `b-base + b-off` using ASCII
case-insensitive equality (`A..Z` == `a..z`).

</div>
</article>

<article class="doc-entry" id="v-dma-field-value">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">dma-field-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code><span class="doc-sig-links"><a href="#v-dma-field-value" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L629" title="View source at line 629">Source</a></span></div>
<div class="doc-body">

Scan an HTTP header field value in DMA region `[base + start, base + end)`.
Returns `>= 0` for the byte offset of `\r`, `-1` if incomplete, or `-2` if an
illegal control byte / bare `\n` / `0x7F` is encountered.

</div>
</article>

<article class="doc-entry" id="v-dma-find-byte">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">dma-find-byte</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code><span class="doc-sig-links"><a href="#v-dma-find-byte" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L486" title="View source at line 486">Source</a></span></div>
<div class="doc-body">

Find the first occurrence of `needle` in DMA region `[base + start, base + end)`.
Returns the byte offset in `[start, end)` or `-1` if not found.

</div>
</article>

<article class="doc-entry" id="v-dma-find-crlf">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">dma-find-crlf</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code><span class="doc-sig-links"><a href="#v-dma-find-crlf" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L558" title="View source at line 558">Source</a></span></div>
<div class="doc-body">

Find the first `\r\n` sequence in DMA region `[base + start, base + end)`.
Returns the byte offset of `\r` or `-1` if not found.

</div>
</article>

<article class="doc-entry" id="v-dma-http-token">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">dma-http-token</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/concurrent/mvar/" title="MVar">MVar</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-dma-http-token" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L592" title="View source at line 592">Source</a></span></div>
<div class="doc-body">

Scan RFC 9110 `tchar` bytes in DMA region `[base + start, base + end)`.
Returns the offset of the first non-`tchar` byte, or `end` if all bytes are valid.

</div>
</article>

<article class="doc-entry" id="v-find-byte">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">find-byte</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-find-byte" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L185" title="View source at line 185">Source</a></span></div>
<div class="doc-body">

Find the first occurrence of `needle` in `b[start..end)` (clamped to `bytes-len b`).

</div>
</article>

<article class="doc-entry" id="v-find-crlf">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">find-crlf</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-find-crlf" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L255" title="View source at line 255">Source</a></span></div>
<div class="doc-body">

Find the first `\r\n` sequence in `b[start..end)` (clamped to `bytes-len b`),
including sequences straddling 16-byte SIMD block boundaries.

</div>
</article>

<article class="doc-entry" id="v-mask-any-of4">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mask-any-of4</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-mask-any-of4" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L54" title="View source at line 54">Source</a></span></div>
<div class="doc-body">

16-bit bitmask where bit `k` is 1 iff byte lane `k` equals any of `b0`, `b1`, `b2`, or `b3`.

</div>
</article>

<article class="doc-entry" id="v-mask-eq-byte">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mask-eq-byte</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-mask-eq-byte" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L47" title="View source at line 47">Source</a></span></div>
<div class="doc-body">

16-bit bitmask where bit `k` is 1 iff byte lane `k` of `chunk` equals `needle`.

</div>
</article>

<article class="doc-entry" id="v-mask-field-value-invalid">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mask-field-value-invalid</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-mask-field-value-invalid" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L90" title="View source at line 90">Source</a></span></div>
<div class="doc-body">

16-bit bitmask where bit `k` is 1 iff byte lane `k` is an HTTP field-value
control/invalid byte: `< 0x20` (excluding HTAB `0x09`) or `0x7F` (DEL).
Note that CR (`0x0D`) and LF (`0x0A`) are flagged so field-value scanners stop
on both line terminators and illegal control bytes in a single SIMD pass.

</div>
</article>

<article class="doc-entry" id="v-mask-http-tchar-invalid">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mask-http-tchar-invalid</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-mask-http-tchar-invalid" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L72" title="View source at line 72">Source</a></span></div>
<div class="doc-body">

16-bit bitmask where bit `k` is 1 iff byte lane `k` is NOT an RFC 9110 `tchar`:
  `tchar = "!" / "#" / "$" / "%" / "&" / "'" / "*" / "+" / "-" / "."
         / "^" / "_" / "`" / "|" / "~" / DIGIT / ALPHA`

Uses a two-nibble `simd-u8x16-shuffle` LUT:
  * High nibble `hi in {2,3,4,5,6,7}` maps to one-hot bit `1 << (hi - 2)` (`0x00` for all other `hi`, including `0x80..0xFF`).
  * Low nibble `lo in 0..15` maps to the 6-bit mask of valid high nibbles for that `lo`.
  * A byte is a valid `tchar` iff `(lo_lut[lo] & hi_lut[hi]) != 0` — exact across all 256 byte values.

</div>
</article>

<article class="doc-entry" id="v-scan-field-value">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">scan-field-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code><span class="doc-sig-links"><a href="#v-scan-field-value" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L357" title="View source at line 357">Source</a></span></div>
<div class="doc-body">

Scan an HTTP header field value in `b[start..end)` (clamped to `bytes-len b`).
Returns:
  * `>= 0`: byte offset of the first `\r` (`0x0D`) encountered after valid bytes
  * `-1`: incomplete (reached `end` without seeing `\r` or an illegal byte)
  * `-2`: illegal control byte (`< 0x20` other than HTAB `0x09` and `\r`, including bare `\n` and NUL) or `0x7F`

</div>
</article>

<article class="doc-entry" id="v-scan-http-token">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">scan-http-token</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-scan-http-token" title="Permalink">#</a><a href="/packages/stdlib/engine/simd/scan/source/#L300" title="View source at line 300">Source</a></span></div>
<div class="doc-body">

Scan RFC 9110 `tchar` bytes in `b[start..end)` and return the offset of the
first non-`tchar` byte (or `end`, clamped to `bytes-len b`, if all bytes are valid).

</div>
</article>
