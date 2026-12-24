# prim/simd-ext

Extended 128-bit SIMD byte-shuffle, bitwise lane, and hardware Castagnoli CRC32C primitives.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import prim/simd-ext</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/prim/simd-ext/source/">View source</a><a href="/packages/search/?q=%2Bprim/simd-ext">Search module</a><a href="/reference-sources/prim/simd-ext.cinch" download="simd-ext.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [prim/wide](wide.md).

<details class="doc-notes"><summary>Module notes</summary>

Extended 128-bit SIMD byte-shuffle, bitwise lane, and hardware Castagnoli CRC32C primitives.
Every primitive carries `justify verify` and discharges to LRAT-certified `TrustTier::KernelCert`
across x86_64, aarch64, and the portable LLVM baseline with zero `unsafe` or `Assumed` bodies.

</details>

<details class="doc-synopsis" open><summary>Synopsis (7 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-hw-crc32c-u32">hw-crc32c-u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">hw-crc32c-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-hw-crc32c-u64">hw-crc32c-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">hw-crc32c-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-hw-crc32c-u8">hw-crc32c-u8</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">hw-crc32c-u8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-simd-u8x16-not">simd-u8x16-not</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-not</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li><li><a class="syn-name" href="#v-simd-u8x16-or">simd-u8x16-or</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-or</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li><li><a class="syn-name" href="#v-simd-u8x16-shuffle">simd-u8x16-shuffle</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-shuffle</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li><li><a class="syn-name" href="#v-simd-u8x16-xor">simd-u8x16-xor</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-xor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-hw-crc32c-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">hw-crc32c-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-hw-crc32c-u32" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L550" title="View source at line 550">Source</a></span></div>
<div class="doc-body">

Fold four little-endian bytes into a Castagnoli CRC32C accumulator (polynomial 0x82F63B78).

</div>
</article>

<article class="doc-entry" id="v-hw-crc32c-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">hw-crc32c-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-hw-crc32c-u64" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L725" title="View source at line 725">Source</a></span></div>
<div class="doc-body">

Fold eight little-endian bytes into a Castagnoli CRC32C accumulator (polynomial 0x82F63B78).

</div>
</article>

<article class="doc-entry" id="v-hw-crc32c-u8">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">hw-crc32c-u8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U8">U8</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-hw-crc32c-u8" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L493" title="View source at line 493">Source</a></span></div>
<div class="doc-body">

Fold one byte into a Castagnoli CRC32C accumulator (polynomial 0x82F63B78).

</div>
</article>

<article class="doc-entry" id="v-simd-u8x16-not">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-not</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-simd-u8x16-not" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L486" title="View source at line 486">Source</a></span></div>
<div class="doc-body">

Bitwise NOT across all 16 byte lanes of a U128.

</div>
</article>

<article class="doc-entry" id="v-simd-u8x16-or">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-or</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-simd-u8x16-or" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L479" title="View source at line 479">Source</a></span></div>
<div class="doc-body">

Bitwise OR across all 16 byte lanes of a U128.

</div>
</article>

<article class="doc-entry" id="v-simd-u8x16-shuffle">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-shuffle</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-simd-u8x16-shuffle" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L12" title="View source at line 12">Source</a></span></div>
<div class="doc-body">

16-byte SIMD lane lookup: for each lane i in 0..15, if idx[i] >= 16 then 0 else tbl[idx[i]].
Bit-identical across x86_64 (masked pshufb), aarch64 (NEON tbl), and portable LLVM across all 256 byte values.

</div>
</article>

<article class="doc-entry" id="v-simd-u8x16-xor">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">simd-u8x16-xor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-simd-u8x16-xor" title="Permalink">#</a><a href="/packages/stdlib/prim/simd-ext/source/#L472" title="View source at line 472">Source</a></span></div>
<div class="doc-body">

Bitwise XOR across all 16 byte lanes of a U128.

</div>
</article>
