# data/mutable/map/float

Explicit IEEE floating key policies without global equality or hashing instances.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/mutable/map/float</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/mutable/map/float/source/">View source</a><a href="/packages/search/?q=%2Bdata/mutable/map/float">Search module</a><a href="/reference-sources/data/mutable/map/float.cinch" download="float.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/machine](../../machine.md), [data/mutable/map](../map.md).

<details class="doc-notes"><summary>Module notes</summary>

Explicit IEEE floating key policies without global equality or hashing instances.
Signed zeros share a digest and compare equally. NaNs remain non-reflexive:
they can be stored and enumerated but cannot be found or deleted by key.

</details>

<details class="doc-synopsis" open><summary>Synopsis (2 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-f32-ieee-policy">f32-ieee-policy</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">f32-ieee-policy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/map/#t-KeyPolicy" title="data/mutable/map.KeyPolicy">KeyPolicy</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F32">F32</a></code></li><li><a class="syn-name" href="#v-f64-ieee-policy">f64-ieee-policy</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">f64-ieee-policy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/map/#t-KeyPolicy" title="data/mutable/map.KeyPolicy">KeyPolicy</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F64">F64</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-f32-ieee-policy">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">f32-ieee-policy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/map/#t-KeyPolicy" title="data/mutable/map.KeyPolicy">KeyPolicy</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F32">F32</a></code><span class="doc-sig-links"><a href="#v-f32-ieee-policy" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/map/float/source/#L25" title="View source at line 25">Source</a></span></div>
<div class="doc-body">

Select binary32 IEEE equality explicitly, including non-reflexive NaN keys.

</div>
</article>

<article class="doc-entry" id="v-f64-ieee-policy">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">f64-ieee-policy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/mutable/map/#t-KeyPolicy" title="data/mutable/map.KeyPolicy">KeyPolicy</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F64">F64</a></code><span class="doc-sig-links"><a href="#v-f64-ieee-policy" title="Permalink">#</a><a href="/packages/stdlib/data/mutable/map/float/source/#L29" title="View source at line 29">Source</a></span></div>
<div class="doc-body">

Select binary64 IEEE equality explicitly, including equivalent signed zeros.

</div>
</article>
