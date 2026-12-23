# foreign/ptr

Zero-cost aliases for raw and managed external pointers.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import foreign/ptr</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/foreign/ptr/source/">View source</a><a href="/packages/search/?q=%2Bforeign/ptr">Search module</a><a href="/reference-sources/foreign/ptr.cinch" download="ptr.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

<details class="doc-notes"><summary>Module notes</summary>

Foreign.Ptr: zero-cost aliases for managed external pointers.

</details>

<details class="doc-synopsis" open><summary>Synopsis (2 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-ForeignPtr">ForeignPtr</a><code class="syn-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">ForeignPtr</strong> <span class="tok-variable">t</span> = <span class="tok-constructor">Managed</span> (<span class="tok-constructor">RawPtr</span> <span class="tok-variable">t</span>)</code></li><li><a class="syn-name" href="#t-Ptr">Ptr</a><code class="syn-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">Ptr</strong> <span class="tok-variable">t</span> = <span class="tok-constructor">RawPtr</span> <span class="tok-variable">t</span></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-ForeignPtr">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">ForeignPtr</strong> <span class="tok-variable">t</span> = <span class="tok-constructor">Managed</span> (<span class="tok-constructor">RawPtr</span> <span class="tok-variable">t</span>)</code><span class="doc-sig-links"><a href="#t-ForeignPtr" title="Permalink">#</a><a href="/packages/stdlib/foreign/ptr/source/#L7" title="View source at line 7">Source</a></span></div>
</article>

<article class="doc-entry" id="t-Ptr">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">Ptr</strong> <span class="tok-variable">t</span> = <span class="tok-constructor">RawPtr</span> <span class="tok-variable">t</span></code><span class="doc-sig-links"><a href="#t-Ptr" title="Permalink">#</a><a href="/packages/stdlib/foreign/ptr/source/#L5" title="View source at line 5">Source</a></span></div>
</article>
