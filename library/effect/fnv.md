# effect/fnv

Inspectable FNV hashing sinks, generic byte-writer composition and bounded reader-to-hash copying with advanced continuations.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/fnv</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/fnv/source/">View source</a><a href="/packages/search/?q=%2Beffect/fnv">Search module</a><a href="/reference-sources/effect/fnv.cinch" download="fnv.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bytes](../data/bytes.md), [data/machine](../data/machine.md), [data/option](../data/option.md), [data/result](../data/result.md), [effect/stream](stream.md), [text/fnv/state](../text/fnv/state.md).

<details class="doc-notes"><summary>Module notes</summary>

FNV hashing sinks with explicit, inspectable continuation states.
Every write accepts its entire input and preserves earlier hash handles.
Stream copying returns the advanced source and hash even on source failure.
No adapter retains input buffers or closes borrowed readers.

</details>

<details class="doc-synopsis" open><summary>Synopsis (6 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Writer">Writer</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Writer</strong></code></li><li><a class="syn-name" href="#v-copy">copy</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">copy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-ByteReader" title="effect/stream.ByteReader">ByteReader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-StreamError" title="effect/stream.StreamError">StreamError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-ByteReader" title="effect/stream.ByteReader">ByteReader</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a>))</code></li><li><a class="syn-name" href="#v-hashing-writer">hashing-writer</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">hashing-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/fnv/state/#t-State" title="text/fnv/state.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-ByteWriter" title="effect/stream.ByteWriter">ByteWriter</a></code></li><li><a class="syn-name" href="#v-write">write</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">write</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a>)</code></li><li><a class="syn-name" href="#v-writer">writer</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/fnv/state/#t-State" title="text/fnv/state.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a></code></li><li><a class="syn-name" href="#v-writer-state">writer-state</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">writer-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/fnv/state/#t-State" title="text/fnv/state.State">State</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Writer">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Writer</strong></code><span class="doc-sig-links"><a href="#t-Writer" title="Permalink">#</a><a href="/packages/stdlib/effect/fnv/source/#L22" title="View source at line 22">Source</a></span></div>
<div class="doc-body">

An immutable scalar hash sink with no borrowed runtime resources.
Generic ByteWriter adapters carry their own runtime identity.

</div>
</article>

# Values

<article class="doc-entry" id="v-copy">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">copy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-ByteReader" title="effect/stream.ByteReader">ByteReader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-StreamError" title="effect/stream.StreamError">StreamError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, (<a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-ByteReader" title="effect/stream.ByteReader">ByteReader</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a>))</code><span class="doc-sig-links"><a href="#v-copy" title="Permalink">#</a><a href="/packages/stdlib/effect/fnv/source/#L54" title="View source at line 54">Source</a></span></div>
<div class="doc-body">

Hash a reader through EOF, returning the accepted count and both advanced handles.
A zero chunk size is rejected without reading. Source errors retain the hash of
every earlier successful chunk and the advanced source returned with the failure.

</div>
</article>

<article class="doc-entry" id="v-hashing-writer">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">hashing-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/fnv/state/#t-State" title="text/fnv/state.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/stream/#t-ByteWriter" title="effect/stream.ByteWriter">ByteWriter</a></code><span class="doc-sig-links"><a href="#v-hashing-writer" title="Permalink">#</a><a href="/packages/stdlib/effect/fnv/source/#L42" title="View source at line 42">Source</a></span></div>
<div class="doc-body">

Expose a hash-only sink through the generic writer protocol for composition.
Use FnvWriter or fnv-copy when the advanced hash must remain directly inspectable.

</div>
</article>

<article class="doc-entry" id="v-write">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">write</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a>)</code><span class="doc-sig-links"><a href="#v-write" title="Permalink">#</a><a href="/packages/stdlib/effect/fnv/source/#L36" title="View source at line 36">Source</a></span></div>
<div class="doc-body">

Hash every input byte and return its accepted count and advanced sink.
Empty input succeeds without changing the digest; resource exhaustion follows runtime policy.

</div>
</article>

<article class="doc-entry" id="v-writer">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/fnv/state/#t-State" title="text/fnv/state.State">State</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a></code><span class="doc-sig-links"><a href="#v-writer" title="Permalink">#</a><a href="/packages/stdlib/effect/fnv/source/#L27" title="View source at line 27">Source</a></span></div>
<div class="doc-body">

Begin a sink from any initial or restored FNV state.

</div>
</article>

<article class="doc-entry" id="v-writer-state">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">writer-state</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fnv/#t-Writer" title="effect/fnv.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/fnv/state/#t-State" title="text/fnv/state.State">State</a></code><span class="doc-sig-links"><a href="#v-writer-state" title="Permalink">#</a><a href="/packages/stdlib/effect/fnv/source/#L31" title="View source at line 31">Source</a></span></div>
<div class="doc-body">

Inspect the current hash without advancing the sink or changing earlier handles.

</div>
</article>
