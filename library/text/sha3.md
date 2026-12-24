# text/sha3

SHA3-224/256/384/512, SHAKE128/256 and cSHAKE128/256 over a register-resident Keccak permutation, with persistent sponges, output readers and checkpoints.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/sha3</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/sha3/source/">View source</a><a href="/packages/search/?q=%2Btext/sha3">Search module</a><a href="/reference-sources/text/sha3.cinch" download="sha3.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/arithmetic](../algebra/arithmetic.md), [algebra/bits](../algebra/bits.md), [data/bytes](../data/bytes.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/option](../data/option.md), [data/result](../data/result.md), [data/string](../data/string.md), [prim/wide](../prim/wide.md), [text/binary](binary.md).

<details class="doc-notes"><summary>Module notes</summary>

SHA3-224/256/384/512 digests, SHAKE128/256 and cSHAKE128/256 extendable output, persistent sponges and checkpoints.
Keccak-f[1600] runs as a register-resident twenty-four-round loop over twenty-five
private 64-bit lanes with native constant rotates and a constant round-table lookup.
A sponge is sequential across rounds, so single-message hashing is scalar rather
than SIMD. Updates absorb checked rate-sized blocks directly from the input buffer
and copy pending tails into private storage. Retaining a state or reader branches
the computation; buffers returned or accepted are never aliased by a state.

</details>

<details class="doc-synopsis"><summary>Synopsis (37 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-ShakeReader">ShakeReader</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ShakeReader</strong></code></li><li><a class="syn-name" href="#t-State">State</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">State</strong></code></li><li><a class="syn-name" href="#t-StateError">StateError</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">StateError</strong></code></li><li><a class="syn-name" href="#v-cshake128-state">cshake128-state</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cshake128-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-cshake256-state">cshake256-state</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cshake256-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-shake-read">shake-read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake-read</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-ShakeReader" title="text/sha3.ShakeReader">ShakeReader</a>)</code></li><li><a class="syn-name" href="#v-shake-reader-read">shake-reader-read</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake-reader-read</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-ShakeReader" title="text/sha3.ShakeReader">ShakeReader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-ShakeReader" title="text/sha3.ShakeReader">ShakeReader</a>)</code></li><li><a class="syn-name" href="#v-shake128-state">shake128-state</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake128-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-shake128-sum">shake128-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake128-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-shake128-x2-sum">shake128-x2-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake128-x2-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)</code></li><li><a class="syn-name" href="#v-shake128-x4-batch">shake128-x4-batch</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake128-x4-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-shake128-x4-sum">shake128-x4-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake128-x4-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)))</code></li><li><a class="syn-name" href="#v-shake128-x8-batch">shake128-x8-batch</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake128-x8-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-shake256-state">shake256-state</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake256-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-shake256-sum">shake256-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake256-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-shake256-x2-sum">shake256-x2-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake256-x2-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)</code></li><li><a class="syn-name" href="#v-shake256-x4-batch">shake256-x4-batch</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake256-x4-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-shake256-x4-sum">shake256-x4-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake256-x4-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)))</code></li><li><a class="syn-name" href="#v-shake256-x8-batch">shake256-x8-batch</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">shake256-x8-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-state-append">state-append</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-append</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-state-append-save">state-append-save</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-append-save</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-state-block-size">state-block-size</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-block-size</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-state-error-message">state-error-message</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-error-message</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-state-load">state-load</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-load</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-state-reset">state-reset</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-reset</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-state-save">state-save</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-save</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-state-size">state-size</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-size</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-state-sum">state-sum</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-state-update">state-update</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state-update</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-state224">state224</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state224</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-state256">state256</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state256</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-state384">state384</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state384</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-state512">state512</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">state512</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code></li><li><a class="syn-name" href="#v-sum224">sum224</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sum224</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-sum256">sum256</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sum256</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-sum384">sum384</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sum384</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-sum512">sum512</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sum512</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-ShakeReader">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ShakeReader</strong></code><span class="doc-sig-links"><a href="#t-ShakeReader" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L47" title="View source at line 47">Source</a></span></div>
<div class="doc-body">

A squeezing sponge for extendable output: variant code, bytes already read from the current block, lanes.

</div>
</article>

<article class="doc-entry" id="t-State">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">State</strong></code><span class="doc-sig-links"><a href="#t-State" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L42" title="View source at line 42">Source</a></span></div>
<div class="doc-body">

An absorbing sponge: variant code, lanes to restore on reset, copied pending bytes and current lanes.
Codes 1-4 are SHA3-224/256/384/512, 5-6 SHAKE128/256 and 7-8 cSHAKE128/256.
Pending bytes are always fewer than one rate-sized block.

</div>
</article>

<article class="doc-entry" id="t-StateError">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">StateError</strong></code><span class="doc-sig-links"><a href="#t-StateError" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L687" title="View source at line 687">Source</a></span></div>
<div class="doc-body">

A checkpoint's identifier, exact byte length or pending length is invalid.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-InvalidSha3StateIdentifier"><code><strong class="tok-constructor">InvalidSha3StateIdentifier</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a></code><div class="doc-child-prose">The four-byte kec/variant identifier is absent or differs from the template's variant.</div></li><li id="k-InvalidSha3StateSize"><code><strong class="tok-constructor">InvalidSha3StateSize</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a></code><div class="doc-child-prose">Expected complete checkpoint length and actual input length, in that order.</div></li><li id="k-InvalidSha3StateTail"><code><strong class="tok-constructor">InvalidSha3StateTail</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a></code><div class="doc-child-prose">The recorded pending length is not below the variant's rate.</div></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-cshake128-state">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cshake128-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-cshake128-state" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L106" title="View source at line 106">Source</a></span></div>
<div class="doc-body">

cSHAKE128 with a function name and customization string. With both empty it is exactly SHAKE128.

</div>
</article>

<article class="doc-entry" id="v-cshake256-state">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cshake256-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-cshake256-state" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L110" title="View source at line 110">Source</a></span></div>
<div class="doc-body">

cSHAKE256 with a function name and customization string. With both empty it is exactly SHAKE256.

</div>
</article>

<article class="doc-entry" id="v-shake-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake-read</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-ShakeReader" title="text/sha3.ShakeReader">ShakeReader</a>)</code><span class="doc-sig-links"><a href="#v-shake-read" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L588" title="View source at line 588">Source</a></span></div>
<div class="doc-body">

Finalize a copy of the sponge and read its first output bytes; the reader continues the stream.
Fixed-size variants may be read past their digest size, which yields their underlying sponge output.

</div>
</article>

<article class="doc-entry" id="v-shake-reader-read">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake-reader-read</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-ShakeReader" title="text/sha3.ShakeReader">ShakeReader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-ShakeReader" title="text/sha3.ShakeReader">ShakeReader</a>)</code><span class="doc-sig-links"><a href="#v-shake-reader-read" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L593" title="View source at line 593">Source</a></span></div>
<div class="doc-body">

Read the next output bytes, permuting whenever a rate-sized block is exhausted.

</div>
</article>

<article class="doc-entry" id="v-shake128-state">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake128-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-shake128-state" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L98" title="View source at line 98">Source</a></span></div>
<div class="doc-body">

Initial SHAKE128 state, with 128-bit security and a 168-byte rate.

</div>
</article>

<article class="doc-entry" id="v-shake128-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake128-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-shake128-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L451" title="View source at line 451">Source</a></span></div>
<div class="doc-body">

Read exactly the requested number of SHAKE128 output bytes for a complete input.

</div>
</article>

<article class="doc-entry" id="v-shake128-x2-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake128-x2-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)</code><span class="doc-sig-links"><a href="#v-shake128-x2-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L403" title="View source at line 403">Source</a></span></div>
<div class="doc-body">

Return two independent SHAKE128 outputs, using 2-way SIMD Keccak when inputs share a length.

</div>
</article>

<article class="doc-entry" id="v-shake128-x4-batch">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake128-x4-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-shake128-x4-batch" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L419" title="View source at line 419">Source</a></span></div>
<div class="doc-body">

Return concatenated 4-way SHAKE128 output (`4 * count` bytes) from `4 * in-len` packed input bytes.

</div>
</article>

<article class="doc-entry" id="v-shake128-x4-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake128-x4-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)))</code><span class="doc-sig-links"><a href="#v-shake128-x4-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L411" title="View source at line 411">Source</a></span></div>
<div class="doc-body">

Return four independent SHAKE128 outputs, using 4-way SIMD Keccak when inputs share a length.

</div>
</article>

<article class="doc-entry" id="v-shake128-x8-batch">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake128-x8-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-shake128-x8-batch" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L427" title="View source at line 427">Source</a></span></div>
<div class="doc-body">

Return concatenated 8-way SHAKE128 output (`8 * count` bytes) from `8 * in-len` packed input bytes.

</div>
</article>

<article class="doc-entry" id="v-shake256-state">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake256-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-shake256-state" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L102" title="View source at line 102">Source</a></span></div>
<div class="doc-body">

Initial SHAKE256 state, with 256-bit security and a 136-byte rate.

</div>
</article>

<article class="doc-entry" id="v-shake256-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake256-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-shake256-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L455" title="View source at line 455">Source</a></span></div>
<div class="doc-body">

Read exactly the requested number of SHAKE256 output bytes for a complete input.

</div>
</article>

<article class="doc-entry" id="v-shake256-x2-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake256-x2-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)</code><span class="doc-sig-links"><a href="#v-shake256-x2-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L407" title="View source at line 407">Source</a></span></div>
<div class="doc-body">

Return two independent SHAKE256 outputs, using 2-way SIMD Keccak when inputs share a length.

</div>
</article>

<article class="doc-entry" id="v-shake256-x4-batch">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake256-x4-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-shake256-x4-batch" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L423" title="View source at line 423">Source</a></span></div>
<div class="doc-body">

Return concatenated 4-way SHAKE256 output (`4 * count` bytes) from `4 * in-len` packed input bytes.

</div>
</article>

<article class="doc-entry" id="v-shake256-x4-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake256-x4-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>)))</code><span class="doc-sig-links"><a href="#v-shake256-x4-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L415" title="View source at line 415">Source</a></span></div>
<div class="doc-body">

Return four independent SHAKE256 outputs, using 4-way SIMD Keccak when inputs share a length.

</div>
</article>

<article class="doc-entry" id="v-shake256-x8-batch">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">shake256-x8-batch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-shake256-x8-batch" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L431" title="View source at line 431">Source</a></span></div>
<div class="doc-body">

Return concatenated 8-way SHAKE256 output (`8 * count` bytes) from `8 * in-len` packed input bytes.

</div>
</article>

<article class="doc-entry" id="v-state-append">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-append</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-state-append" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L583" title="View source at line 583">Source</a></span></div>
<div class="doc-body">

Append the digest to a copied prefix, preserving the state and caller buffer.

</div>
</article>

<article class="doc-entry" id="v-state-append-save">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-append-save</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-state-append-save" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L683" title="View source at line 683">Source</a></span></div>
<div class="doc-body">

Append the complete checkpoint to a copied prefix without mutating either input.

</div>
</article>

<article class="doc-entry" id="v-state-block-size">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-block-size</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-state-block-size" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L526" title="View source at line 526">Source</a></span></div>
<div class="doc-body">

Rate in bytes: the block size absorbed per permutation.

</div>
</article>

<article class="doc-entry" id="v-state-error-message">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-error-message</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-state-error-message" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L696" title="View source at line 696">Source</a></span></div>
<div class="doc-body">

Render identifier, size and pending-length errors.

</div>
</article>

<article class="doc-entry" id="v-state-load">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-load</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-StateError" title="text/sha3.StateError">StateError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state-load" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L717" title="View source at line 717">Source</a></span></div>
<div class="doc-body">

Restore a checkpoint for the template's variant, copying only live pending bytes.
Identifier checks precede the exact-size check, which precedes the pending-length check.

</div>
</article>

<article class="doc-entry" id="v-state-reset">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-reset</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state-reset" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L518" title="View source at line 518">Source</a></span></div>
<div class="doc-body">

Return to the variant's initial lanes, keeping any cSHAKE customization; the supplied state is unchanged.

</div>
</article>

<article class="doc-entry" id="v-state-save">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-save</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-state-save" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L657" title="View source at line 657">Source</a></span></div>
<div class="doc-body">

Return 573 checkpoint bytes: ASCII kec, the variant byte, initial lanes, current lanes,
the pending length byte and the pending bytes zero-padded to the largest rate (168).

</div>
</article>

<article class="doc-entry" id="v-state-size">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-size</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-state-size" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L522" title="View source at line 522">Source</a></span></div>
<div class="doc-body">

Digest size of a fixed variant, or the default output length (32 or 64) of an extendable one.

</div>
</article>

<article class="doc-entry" id="v-state-sum">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-sum</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-state-sum" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L579" title="View source at line 579">Source</a></span></div>
<div class="doc-body">

Return the fixed-size digest, or the default-length output of an extendable variant, without changing the state.

</div>
</article>

<article class="doc-entry" id="v-state-update">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state-update</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state-update" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L460" title="View source at line 460">Source</a></span></div>
<div class="doc-body">

Absorb a complete chunk without mutating any previous state or retaining the input buffer.
Empty chunks preserve the supplied state.

</div>
</article>

<article class="doc-entry" id="v-state224">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state224</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state224" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L82" title="View source at line 82">Source</a></span></div>
<div class="doc-body">

Initial SHA3-224 state.

</div>
</article>

<article class="doc-entry" id="v-state256">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state256</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state256" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L86" title="View source at line 86">Source</a></span></div>
<div class="doc-body">

Initial SHA3-256 state.

</div>
</article>

<article class="doc-entry" id="v-state384">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state384</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state384" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L90" title="View source at line 90">Source</a></span></div>
<div class="doc-body">

Initial SHA3-384 state.

</div>
</article>

<article class="doc-entry" id="v-state512">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">state512</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/sha3/#t-State" title="text/sha3.State">State</a></code><span class="doc-sig-links"><a href="#v-state512" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L94" title="View source at line 94">Source</a></span></div>
<div class="doc-body">

Initial SHA3-512 state.

</div>
</article>

<article class="doc-entry" id="v-sum224">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sum224</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-sum224" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L435" title="View source at line 435">Source</a></span></div>
<div class="doc-body">

Compute a fresh 28-byte SHA3-224 digest.

</div>
</article>

<article class="doc-entry" id="v-sum256">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sum256</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-sum256" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L439" title="View source at line 439">Source</a></span></div>
<div class="doc-body">

Compute a fresh 32-byte SHA3-256 digest.

</div>
</article>

<article class="doc-entry" id="v-sum384">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sum384</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-sum384" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L443" title="View source at line 443">Source</a></span></div>
<div class="doc-body">

Compute a fresh 48-byte SHA3-384 digest.

</div>
</article>

<article class="doc-entry" id="v-sum512">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sum512</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-sum512" title="Permalink">#</a><a href="/packages/stdlib/text/sha3/source/#L447" title="View source at line 447">Source</a></span></div>
<div class="doc-body">

Compute a fresh 64-byte SHA3-512 digest.

</div>
</article>
