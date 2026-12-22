# text/zlib

RFC 1950 zlib and raw DEFLATE compression (backed by text/flate LZ77 + dynamic Huffman) and decompression with named error results.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/zlib</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/zlib/source/">View source</a><a href="/packages/search/?q=%2Btext/zlib">Search module</a><a href="/reference-sources/text/zlib.cinch" download="zlib.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/arithmetic](../algebra/arithmetic.md), [algebra/bits](../algebra/bits.md), [algebra/semigroup](../algebra/semigroup.md), [data/bytes](../data/bytes.md), [data/list](../data/list.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/option](../data/option.md), [data/result](../data/result.md), [text/checksum](checksum.md), [text/flate](flate.md).

<details class="doc-notes"><summary>Module notes</summary>

Text.Zlib: DEFLATE and its zlib wrapper (RFC 1951 under RFC 1950).

`inflate` is the complete decoder: stored blocks, fixed-Huffman
blocks and dynamic Huffman blocks (the code-length alphabet's
16/17/18 repeat codes included), LZ77 back-references over the full
length and distance tables, the header's CM/CINFO/FDICT/FCHECK
fields, and the trailing Adler-32. `deflate` and `deflate-raw`
perform real RFC 1951 DEFLATE compression via `Text.Flate` (LZ77
matching with fixed/dynamic/stored block selection), with explicit
`deflate-level` / `deflate-raw-level` variants for choosing a
`FlateCompression` level and `deflate-stored` / `deflate-raw-stored`
preserved for uncompressed stored-block output. `inflate (deflate x)
== x` holds for every input, and interoperability is verified against
independent decoders in seed/tests/lib_zlib.rs.

THE DESIGN LAW SHAPE: decoding never guesses. Nothing here produces
bytes it cannot justify, and every refusal names itself:
  `BadHeader`       the two header bytes do not describe a zlib
                    stream: CM other than 8, CINFO above 7 (a
                    window past 32K), FDICT set (no dictionary
                    support here), or the CMF/FLG pair not a
                    multiple of 31 (FCHECK);
  `BadChecksum`     the trailing Adler-32 does not match the decoded
                    bytes;
  `InvalidCode`     the stream's structure is not one DEFLATE
                    defines: the reserved block type (BTYPE 3), a
                    stored block whose NLEN is not LEN's complement,
                    a length or distance code past its alphabet, a
                    distance reaching back past the output's start,
                    a repeat code overrunning the two length
                    arrays, or a Huffman code no code matches;
  `TruncatedStream` the input ends before the stream does: a read
                    past the last byte, or fewer than four bytes
                    where the Adler-32 should be.

NAMED REFUSALS at the boundary (what this module deliberately does
not do): gzip framing lives with the gzip codec; raw blocks are available
through inflate-raw-at, deflate-raw, deflate-raw-level, and
deflate-raw-stored. There is no preset dictionary (an FDICT stream
refuses as `BadHeader`), no streaming or incremental API (inflate takes
the whole stream and returns the whole result, and so does the encoder).
The optional deflate-raw-rle encoder compresses repeated bytes with
fixed Huffman codes and falls back to stored blocks. The zlib wrapper
has no trailing-data check (bytes after the Adler-32 belong to no
stream this module reads).

The window claimed is CINFO 7 in both directions: the decoder
accepts the 32K maximum and the encoder declares exactly what it
writes. `crc32` sits beside the wrapper's Adler-32 because the rest
of the family wants it (gzip's container, PNG), not because zlib
reads it; both are pinned to published vectors in
seed/tests/lib_zlib.rs.

The two spellings are the Ruby ones (`Zlib.adler32`, `Zlib.crc32`)
and, here, also the only legal ones: a digit cannot continue an
identifier across a dash (surface syntax local amendments section
8, so `x-1` is subtraction), which rules out `adler-32`. The
neighbours resolve the same collision the same way by keeping the
digits whole (`sha256-bytes` in Data.Bytes, `f64-to-decimal` in
Data.Machine); the checksum names keep them whole too.

Module scheme (design/base-library.md): `Text.*` is text processing
over String and Bytes, and a byte-stream codec is that family's;
`Bytes` and `Nat` are `Data.*`'s. Ruby item ported: Zlib
(design/stdlib-parity-ruby.md, P39), the inflate/deflate/adler32/
crc32 surface, without the stream object.

Bit order (RFC 1951 3.1.1) is the one place a decoder can be subtly
wrong, so it is stated once and relied on everywhere below: bits
are consumed in stream order, the least significant bit of each
byte first, and every numeric field (LEN, NLEN, HLIT/HDIST/HCLEN,
the extra bits of a length or a distance) is packed least
significant bit first, while a Huffman code is packed most
significant bit first. The single reader below delivers stream
order; the numeric fields accumulate little-endian (`bits-read`)
and the codes accumulate high-bit-first (`huff-walk`).

</details>

<details class="doc-synopsis" open><summary>Synopsis (12 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Error">Error</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code></li><li><a class="syn-name" href="#v-adler32">adler32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">adler32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-crc32">crc32</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">crc32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code></li><li><a class="syn-name" href="#v-deflate">deflate</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-deflate-level">deflate-level</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate-level</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/flate/#t-Compression" title="text/flate.Compression">Compression</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-deflate-raw">deflate-raw</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate-raw</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-deflate-raw-level">deflate-raw-level</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate-raw-level</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/flate/#t-Compression" title="text/flate.Compression">Compression</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-deflate-raw-rle">deflate-raw-rle</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate-raw-rle</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-deflate-raw-stored">deflate-raw-stored</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate-raw-stored</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-deflate-stored">deflate-stored</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">deflate-stored</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-inflate">inflate</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">inflate</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-inflate-raw-at">inflate-raw-at</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">inflate-raw-at</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Error">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code><span class="doc-sig-links"><a href="#t-Error" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L105" title="View source at line 105">Source</a></span></div>
<div class="doc-body">

The named failure vocabulary (the header's four refusals). Every
one is a value, never a fault: a malformed stream is an outcome
the caller reads, and the whole result is discarded (no partial
bytes cross the boundary).

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-BadHeader"><code><strong class="tok-constructor">BadHeader</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a></code></li><li id="k-BadChecksum"><code><strong class="tok-constructor">BadChecksum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a></code></li><li id="k-InvalidCode"><code><strong class="tok-constructor">InvalidCode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a></code></li><li id="k-TruncatedStream"><code><strong class="tok-constructor">TruncatedStream</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a></code></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-adler32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">adler32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-adler32" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L153" title="View source at line 153">Source</a></span></div>
<div class="doc-body">

The Adler-32 checksum over `b`.

</div>
</article>

<article class="doc-entry" id="v-crc32">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">crc32</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U32">U32</a></code><span class="doc-sig-links"><a href="#v-crc32" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L157" title="View source at line 157">Source</a></span></div>
<div class="doc-body">

CRC-32: the IEEE 802.3 polynomial reflected (0xEDB88320).

</div>
</article>

<article class="doc-entry" id="v-deflate">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L749" title="View source at line 749">Source</a></span></div>
<div class="doc-body">

Encode a zlib stream (RFC 1950) using default DEFLATE compression.

</div>
</article>

<article class="doc-entry" id="v-deflate-level">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate-level</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/flate/#t-Compression" title="text/flate.Compression">Compression</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate-level" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L755" title="View source at line 755">Source</a></span></div>
<div class="doc-body">

Encode a zlib stream (RFC 1950) at the given DEFLATE compression level,
setting the header FLEVEL bits accordingly and falling back to stored
blocks if the level is invalid.

</div>
</article>

<article class="doc-entry" id="v-deflate-raw">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate-raw</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate-raw" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L772" title="View source at line 772">Source</a></span></div>
<div class="doc-body">

Encode a raw DEFLATE stream (RFC 1951) using default compression.

</div>
</article>

<article class="doc-entry" id="v-deflate-raw-level">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate-raw-level</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/flate/#t-Compression" title="text/flate.Compression">Compression</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate-raw-level" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L777" title="View source at line 777">Source</a></span></div>
<div class="doc-body">

Encode a raw DEFLATE stream (RFC 1951) at the given compression level,
falling back to stored blocks if the level is invalid.

</div>
</article>

<article class="doc-entry" id="v-deflate-raw-rle">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate-raw-rle</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate-raw-rle" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L791" title="View source at line 791">Source</a></span></div>
<div class="doc-body">

Encode a raw DEFLATE stream using fixed Huffman codes and distance-one
runs of up to 258 bytes. Choose stored blocks when they would be smaller.

</div>
</article>

<article class="doc-entry" id="v-deflate-raw-stored">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate-raw-stored</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate-raw-stored" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L786" title="View source at line 786">Source</a></span></div>
<div class="doc-body">

Encode a raw DEFLATE stream (RFC 1951) using stored blocks of up to
65535 bytes each.

</div>
</article>

<article class="doc-entry" id="v-deflate-stored">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">deflate-stored</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-deflate-stored" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L764" title="View source at line 764">Source</a></span></div>
<div class="doc-body">

Encode a zlib stream (RFC 1950) using uncompressed stored blocks
(header 0x78 0x01, one stored block per 65535-byte chunk, trailing Adler-32).

</div>
</article>

<article class="doc-entry" id="v-inflate">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">inflate</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-inflate" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L426" title="View source at line 426">Source</a></span></div>
<div class="doc-body">

The whole stream: header, blocks, trailing Adler-32.

</div>
</article>

<article class="doc-entry" id="v-inflate-raw-at">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">inflate-raw-at</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/zlib/#t-Error" title="text/zlib.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-inflate-raw-at" title="Permalink">#</a><a href="/packages/stdlib/text/zlib/source/#L437" title="View source at line 437">Source</a></span></div>
<div class="doc-body">

Decode one raw DEFLATE stream at a byte offset. Return its bytes and the
absolute offset following the final padded block. Leave trailing bytes unread.

</div>
</article>
