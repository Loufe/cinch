# text/murmur

MurmurHash2 (32-bit), MurmurHash64A (64-bit), MurmurHash3 x86_32, and MurmurHash3 x64_128.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/murmur</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/murmur/source/">View source</a><a href="/packages/search/?q=%2Btext/murmur">Search module</a><a href="/reference-sources/text/murmur.cinch" download="murmur.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../data/bool.md), [data/bytes](../data/bytes.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/wide](../data/wide.md).

<details class="doc-notes"><summary>Module notes</summary>

High-speed MurmurHash family: MurmurHash2 (32-bit), MurmurHash64A (64-bit),
MurmurHash3 x86_32, and MurmurHash3 x64_128.

All inner loops process full 32-bit, 64-bit, or 128-bit machine words via
`bytes-load-le32-at` / `bytes-load-le64-at` over unboxed `I64` cursors with
pre-hoisted loop bounds and zero heap allocations.

</details>

<details class="doc-synopsis" open><summary>Synopsis (10 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-murmur2">murmur2</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur2</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-murmur2-seeded">murmur2-seeded</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur2-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-murmur2-signed">murmur2-signed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur2-signed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code></li><li><a class="syn-name" href="#v-murmur3-u128">murmur3-u128</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur3-u128</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li><li><a class="syn-name" href="#v-murmur3-u128-pair">murmur3-u128-pair</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur3-u128-pair</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>)</code></li><li><a class="syn-name" href="#v-murmur3-u128-seeded">murmur3-u128-seeded</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur3-u128-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code></li><li><a class="syn-name" href="#v-murmur3-u32">murmur3-u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur3-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-murmur3-u32-seeded">murmur3-u32-seeded</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur3-u32-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-murmur64a">murmur64a</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur64a</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-murmur64a-seeded">murmur64a-seeded</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">murmur64a-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-murmur2">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur2</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-murmur2" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L42" title="View source at line 42">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash2 (32-bit) with seed 0.

</div>
</article>

<article class="doc-entry" id="v-murmur2-seeded">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur2-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-murmur2-seeded" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L46" title="View source at line 46">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash2 (32-bit) with an explicit seed (pass `0x9747b28c` for Apache Kafka).

</div>
</article>

<article class="doc-entry" id="v-murmur2-signed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur2-signed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I32">I32</a></code><span class="doc-sig-links"><a href="#v-murmur2-signed" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L75" title="View source at line 75">Source</a></span></div>
<div class="doc-body">

Signed `I32` view of `murmur2-seeded` (matches JVM `int`).

</div>
</article>

<article class="doc-entry" id="v-murmur3-u128">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur3-u128</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-murmur3-u128" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L269" title="View source at line 269">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash3 x64_128 with seed 0 (`h1 | (h2 << 64)`).

</div>
</article>

<article class="doc-entry" id="v-murmur3-u128-pair">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur3-u128-pair</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>)</code><span class="doc-sig-links"><a href="#v-murmur3-u128-pair" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L231" title="View source at line 231">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash3 x64_128 returning `(h1, h2)`.

</div>
</article>

<article class="doc-entry" id="v-murmur3-u128-seeded">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur3-u128-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="U128">U128</a></code><span class="doc-sig-links"><a href="#v-murmur3-u128-seeded" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L273" title="View source at line 273">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash3 x64_128 with an explicit 32-bit seed (`h1 | (h2 << 64)`).

</div>
</article>

<article class="doc-entry" id="v-murmur3-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur3-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-murmur3-u32" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L159" title="View source at line 159">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash3 x86_32 with seed 0.

</div>
</article>

<article class="doc-entry" id="v-murmur3-u32-seeded">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur3-u32-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-murmur3-u32-seeded" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L163" title="View source at line 163">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash3 x86_32 with an explicit 32-bit seed.

</div>
</article>

<article class="doc-entry" id="v-murmur64a">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur64a</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-murmur64a" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L110" title="View source at line 110">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash64A with seed 0.

</div>
</article>

<article class="doc-entry" id="v-murmur64a-seeded">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">murmur64a-seeded</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-murmur64a-seeded" title="Permalink">#</a><a href="/packages/stdlib/text/murmur/source/#L114" title="View source at line 114">Source</a></span></div>
<div class="doc-body">

Compute MurmurHash64A with an explicit 64-bit seed.

</div>
</article>
