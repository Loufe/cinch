# text/binary

Little- and big-endian integer encoding, checked buffer access, and signed/unsigned varints.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/binary</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/binary/source/">View source</a><a href="/packages/search/?q=%2Btext/binary">Search module</a><a href="/reference-sources/text/binary.cinch" download="binary.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bytes](../data/bytes.md), [data/list](../data/list.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/result](../data/result.md).

<details class="doc-notes"><summary>Module notes</summary>

Unsigned fixed-width integers and signed/unsigned variable-length wire encodings.
Reads accept zero-based byte offsets and return named errors for short input.
Varint reads also return the number of consumed bytes, excluding the offset.
Encoders allocate fresh buffers; put operations check the complete destination
range before writing. Signed varints use zigzag encoding across the full I64
range. Fixed-width words use byte swaps; varint prefix detection
and payload compaction use SWAR, with an exact scalar tail.

</details>

<details class="doc-synopsis" open><summary>Synopsis (15 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-ByteOrder">ByteOrder</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ByteOrder</strong></code></li><li><a class="syn-name" href="#t-Error">Error</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code></li><li><a class="syn-name" href="#v-binary-read-uvarint">binary-read-uvarint</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">binary-read-uvarint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-put-u16">put-u16</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">put-u16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U16">U16</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-put-u32">put-u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">put-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-put-u64">put-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">put-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-read-u16">read-u16</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-u16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U16">U16</a></code></li><li><a class="syn-name" href="#v-read-u32">read-u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-read-u64">read-u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-read-varint">read-varint</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-varint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-u16">u16</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">u16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U16">U16</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-u32">u32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-u64">u64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-uvarint">uvarint</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">uvarint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-varint">varint</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">varint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-ByteOrder">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ByteOrder</strong></code><span class="doc-sig-links"><a href="#t-ByteOrder" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L23" title="View source at line 23">Source</a></span></div>
<div class="doc-body">

Byte significance for fixed-width wire encodings; independent of host byte order.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-LittleEndian"><code><strong class="tok-constructor">LittleEndian</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a></code><div class="doc-child-prose">Store the least significant byte first.</div></li><li id="k-BigEndian"><code><strong class="tok-constructor">BigEndian</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a></code><div class="doc-child-prose">Store the most significant byte first.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Error">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code><span class="doc-sig-links"><a href="#t-Error" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L30" title="View source at line 30">Source</a></span></div>
<div class="doc-body">

A binary input or destination cannot satisfy the requested operation.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-UnexpectedBinaryEnd"><code><strong class="tok-constructor">UnexpectedBinaryEnd</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a></code><div class="doc-child-prose">The complete fixed-width field, destination range or terminated varint is unavailable.</div></li><li id="k-VarintOverflow"><code><strong class="tok-constructor">VarintOverflow</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a></code><div class="doc-child-prose">A varint would require more than 64 payload bits, including an invalid tenth byte.</div></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-binary-read-uvarint">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">binary-read-uvarint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-binary-read-uvarint" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L145" title="View source at line 145">Source</a></span></div>
<div class="doc-body">

Read a terminated unsigned varint at the byte offset and return (value, bytes-consumed). Nonminimal encodings are accepted; incomplete input and 64-bit overflow are distinct errors.

</div>
</article>

<article class="doc-entry" id="v-put-u16">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">put-u16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U16">U16</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-put-u16" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L102" title="View source at line 102">Source</a></span></div>
<div class="doc-body">

Write an unsigned 16-bit field into an existing buffer at the zero-based offset. Check all 2 destination bytes before mutation; failure leaves the buffer unchanged.

</div>
</article>

<article class="doc-entry" id="v-put-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">put-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-put-u32" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L106" title="View source at line 106">Source</a></span></div>
<div class="doc-body">

Write an unsigned 32-bit field into an existing buffer at the zero-based offset. Check all 4 destination bytes before mutation; failure leaves the buffer unchanged.

</div>
</article>

<article class="doc-entry" id="v-put-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">put-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-put-u64" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L112" title="View source at line 112">Source</a></span></div>
<div class="doc-body">

Write an unsigned 64-bit field into an existing buffer at the zero-based offset. Check all 8 destination bytes before mutation; failure leaves the buffer unchanged.

</div>
</article>

<article class="doc-entry" id="v-read-u16">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-u16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U16">U16</a></code><span class="doc-sig-links"><a href="#v-read-u16" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L78" title="View source at line 78">Source</a></span></div>
<div class="doc-body">

Read an unsigned 16-bit field at the zero-based byte offset. Fewer than 2 available bytes returns UnexpectedBinaryEnd; trailing bytes are untouched.

</div>
</article>

<article class="doc-entry" id="v-read-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-read-u32" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L84" title="View source at line 84">Source</a></span></div>
<div class="doc-body">

Read an unsigned 32-bit field at the zero-based byte offset. Fewer than 4 available bytes returns UnexpectedBinaryEnd; trailing bytes are untouched.

</div>
</article>

<article class="doc-entry" id="v-read-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-read-u64" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L90" title="View source at line 90">Source</a></span></div>
<div class="doc-body">

Read an unsigned 64-bit field at the zero-based byte offset. Fewer than 8 available bytes returns UnexpectedBinaryEnd; trailing bytes are untouched.

</div>
</article>

<article class="doc-entry" id="v-read-varint">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-varint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-Error" title="text/binary.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-read-varint" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L159" title="View source at line 159">Source</a></span></div>
<div class="doc-body">

Read and inverse-zigzag an unsigned varint at the byte offset, returning (signed-value, bytes-consumed). Shares the unsigned decoder's truncation and overflow errors.

</div>
</article>

<article class="doc-entry" id="v-u16">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">u16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U16">U16</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-u16" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L49" title="View source at line 49">Source</a></span></div>
<div class="doc-body">

Allocate exactly 2 bytes encoding an unsigned 16-bit value in the selected byte order.

</div>
</article>

<article class="doc-entry" id="v-u32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">u32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-u32" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L53" title="View source at line 53">Source</a></span></div>
<div class="doc-body">

Allocate exactly 4 bytes encoding an unsigned 32-bit value in the selected byte order.

</div>
</article>

<article class="doc-entry" id="v-u64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">u64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/binary/#t-ByteOrder" title="text/binary.ByteOrder">ByteOrder</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-u64" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L60" title="View source at line 60">Source</a></span></div>
<div class="doc-body">

Allocate exactly 8 bytes encoding an unsigned 64-bit value in the selected byte order.

</div>
</article>

<article class="doc-entry" id="v-uvarint">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">uvarint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-uvarint" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L124" title="View source at line 124">Source</a></span></div>
<div class="doc-body">

Encode a U64 in one to ten little-endian base-128 bytes, with the high bit marking continuation. The emitted representation is minimal.

</div>
</article>

<article class="doc-entry" id="v-varint">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">varint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-varint" title="Permalink">#</a><a href="/packages/stdlib/text/binary/source/#L128" title="View source at line 128">Source</a></span></div>
<div class="doc-body">

Zigzag-encode an I64, then encode it as an unsigned varint. Zero maps to 0, -1 to 1, and 1 to 2; both I64 extrema are supported.

</div>
</article>
