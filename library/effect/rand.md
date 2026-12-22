# effect/rand

Pseudorandom sources seeded from operating-system entropy.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/rand</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/rand/source/">View source</a><a href="/packages/search/?q=%2Beffect/rand">Search module</a><a href="/reference-sources/effect/rand.cinch" download="rand.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bytes](../data/bytes.md), [data/bytes/word](../data/bytes/word.md), [data/chacha8](../data/chacha8.md), [data/machine](../data/machine.md), [data/rand](../data/rand.md), [data/result](../data/result.md), [effect/random](random.md).

<details class="doc-notes"><summary>Module notes</summary>

Pseudorandom sources seeded from the operating system: the effectful entry to Data.Rand.

Each call draws fresh seed material from Effect.Random's entropy source (128 bits for PCG, 256 for ChaCha8),
so two sources made this way are independent and unpredictable; drawing from them is then pure and
replayable (keep the source, or its encoding, to replay). Use a ChaCha8 source when outputs must also be
hard to predict from earlier outputs.

</details>

<details class="doc-synopsis" open><summary>Synopsis (2 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-random-chacha8">random-chacha8</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">random-chacha8</strong>: [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/chacha8/#t-Cha8Error" title="data/chacha8.Cha8Error">Cha8Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/chacha8/#t-ChaCha8" title="data/chacha8.ChaCha8">ChaCha8</a></code></li><li><a class="syn-name" href="#v-random-pcg">random-pcg</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">random-pcg</strong>: [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/rand/#t-Pcg" title="data/rand.Pcg">Pcg</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-random-chacha8">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">random-chacha8</strong>: [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/chacha8/#t-Cha8Error" title="data/chacha8.Cha8Error">Cha8Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/chacha8/#t-ChaCha8" title="data/chacha8.ChaCha8">ChaCha8</a></code><span class="doc-sig-links"><a href="#v-random-chacha8" title="Permalink">#</a><a href="/packages/stdlib/effect/rand/source/#L35" title="View source at line 35">Source</a></span></div>
<div class="doc-body">

A ChaCha8 generator seeded with 256 bits of operating-system entropy (the seed always has the required
32 bytes, so the result is Ok whenever the entropy source answers).

</div>
</article>

<article class="doc-entry" id="v-random-pcg">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">random-pcg</strong>: [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/rand/#t-Pcg" title="data/rand.Pcg">Pcg</a></code><span class="doc-sig-links"><a href="#v-random-pcg" title="Permalink">#</a><a href="/packages/stdlib/effect/rand/source/#L28" title="View source at line 28">Source</a></span></div>
<div class="doc-body">

A PCG generator seeded with 128 bits of operating-system entropy.

</div>
</article>
