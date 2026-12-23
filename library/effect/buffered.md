# effect/buffered

Buffered input and output components with explicit independent advanced handles.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/buffered</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/buffered/source/">View source</a><a href="/packages/search/?q=%2Beffect/buffered">Search module</a><a href="/reference-sources/effect/buffered.cinch" download="buffered.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [effect/buffered/reader](buffered/reader.md), [effect/buffered/writer](buffered/writer.md).

<details class="doc-notes"><summary>Module notes</summary>

Buffered input and output components with explicit independent advanced handles.
Reading and writing preserve each other's state. Apply a component operation,
then install its returned component to continue through the combined handle.

</details>

<details class="doc-synopsis" open><summary>Synopsis (6 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-ReadWriter">ReadWriter</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ReadWriter</strong></code></li><li><a class="syn-name" href="#v-read-writer">read-writer</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/reader/#t-Reader" title="effect/buffered/reader.Reader">Reader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/writer/#t-Writer" title="effect/buffered/writer.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a></code></li><li><a class="syn-name" href="#v-read-writer-reader">read-writer-reader</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-writer-reader</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/reader/#t-Reader" title="effect/buffered/reader.Reader">Reader</a></code></li><li><a class="syn-name" href="#v-read-writer-with-reader">read-writer-with-reader</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-writer-with-reader</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/reader/#t-Reader" title="effect/buffered/reader.Reader">Reader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a></code></li><li><a class="syn-name" href="#v-read-writer-with-writer">read-writer-with-writer</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-writer-with-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/writer/#t-Writer" title="effect/buffered/writer.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a></code></li><li><a class="syn-name" href="#v-read-writer-writer">read-writer-writer</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">read-writer-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/writer/#t-Writer" title="effect/buffered/writer.Writer">Writer</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-ReadWriter">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ReadWriter</strong></code><span class="doc-sig-links"><a href="#t-ReadWriter" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/source/#L12" title="View source at line 12">Source</a></span></div>
<div class="doc-body">

A paired reader and writer over the same I/O region, with no implicit flushing or read-ahead coupling.

</div>
</article>

# Values

<article class="doc-entry" id="v-read-writer">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/reader/#t-Reader" title="effect/buffered/reader.Reader">Reader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/writer/#t-Writer" title="effect/buffered/writer.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a></code><span class="doc-sig-links"><a href="#v-read-writer" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/source/#L17" title="View source at line 17">Source</a></span></div>
<div class="doc-body">

Pair existing buffered components without reading, writing or flushing either one.

</div>
</article>

<article class="doc-entry" id="v-read-writer-reader">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-writer-reader</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/reader/#t-Reader" title="effect/buffered/reader.Reader">Reader</a></code><span class="doc-sig-links"><a href="#v-read-writer-reader" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/source/#L21" title="View source at line 21">Source</a></span></div>
<div class="doc-body">

Observe the current reader component; continue with the advanced reader returned by its next operation.

</div>
</article>

<article class="doc-entry" id="v-read-writer-with-reader">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-writer-with-reader</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/reader/#t-Reader" title="effect/buffered/reader.Reader">Reader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a></code><span class="doc-sig-links"><a href="#v-read-writer-with-reader" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/source/#L29" title="View source at line 29">Source</a></span></div>
<div class="doc-body">

Install an advanced reader while preserving the independently advancing writer.

</div>
</article>

<article class="doc-entry" id="v-read-writer-with-writer">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-writer-with-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/writer/#t-Writer" title="effect/buffered/writer.Writer">Writer</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a></code><span class="doc-sig-links"><a href="#v-read-writer-with-writer" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/source/#L33" title="View source at line 33">Source</a></span></div>
<div class="doc-body">

Install an advanced writer while preserving unread input, source errors and reader history.

</div>
</article>

<article class="doc-entry" id="v-read-writer-writer">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">read-writer-writer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/#t-ReadWriter" title="effect/buffered.ReadWriter">ReadWriter</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/buffered/writer/#t-Writer" title="effect/buffered/writer.Writer">Writer</a></code><span class="doc-sig-links"><a href="#v-read-writer-writer" title="Permalink">#</a><a href="/packages/stdlib/effect/buffered/source/#L25" title="View source at line 25">Source</a></span></div>
<div class="doc-body">

Observe the current writer component without performing I/O or implicitly flushing buffered bytes.

</div>
</article>
