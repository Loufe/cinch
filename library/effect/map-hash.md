# effect/map-hash

Operating-system entropy seed generation for data/map-hash.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/map-hash</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/map-hash/source/">View source</a><a href="/packages/search/?q=%2Beffect/map-hash">Search module</a><a href="/reference-sources/effect/map-hash.cinch" download="map-hash.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bytes](../data/bytes.md), [data/bytes/word](../data/bytes/word.md), [data/machine](../data/machine.md), [data/map-hash](../data/map-hash.md), [data/wide](../data/wide.md), [effect/random](random.md).

<details class="doc-notes"><summary>Module notes</summary>

Operating-system entropy seeding for Data.MapHash.

Each call to maphash-make-seed draws 128 bits of fresh entropy from Effect.Random so
independent hash tables obtain distinct, unpredictable keys. All hashing after seed
creation remains pure and deterministic.

</details>

<details class="doc-synopsis" open><summary>Synopsis (1 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-maphash-make-seed">maphash-make-seed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">maphash-make-seed</strong>: [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/map-hash/#t-Seed" title="data/map-hash.Seed">Seed</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-maphash-make-seed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">maphash-make-seed</strong>: [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/map-hash/#t-Seed" title="data/map-hash.Seed">Seed</a></code><span class="doc-sig-links"><a href="#v-maphash-make-seed" title="Permalink">#</a><a href="/packages/stdlib/effect/map-hash/source/#L25" title="View source at line 25">Source</a></span></div>
<div class="doc-body">

Draw 128 bits of operating-system entropy to produce an independent MapSeed.

</div>
</article>
