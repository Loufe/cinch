# text/file-path

POSIX lexical relative paths, locality tests, filesystem-name conversion and search-list splitting.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/file-path</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/file-path/source/">View source</a><a href="/packages/search/?q=%2Btext/file-path">Search module</a><a href="/reference-sources/text/file-path.cinch" download="file-path.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/semigroup](../algebra/semigroup.md), [data/char](../data/char.md), [data/list](../data/list.md), [data/nat](../data/nat.md), [data/option](../data/option.md), [data/string](../data/string.md), [text/path](path.md).

<details class="doc-notes"><summary>Module notes</summary>

Lexical POSIX filesystem paths over UTF-8 text. Relative path calculations
and locality checks use component boundaries and never resolve symbolic links.

</details>

<details class="doc-synopsis" open><summary>Synopsis (4 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-is-local">is-local</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-local</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-localize">localize</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">localize</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-relative">relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">relative</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-split-list">split-list</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-list</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-is-local">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-local</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-local" title="Permalink">#</a><a href="/packages/stdlib/text/file-path/source/#L31" title="View source at line 31">Source</a></span></div>
<div class="doc-body">

A local path is nonempty, relative, and stays beneath its starting directory after lexical cleaning.

</div>
</article>

<article class="doc-entry" id="v-localize">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">localize</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-localize" title="Permalink">#</a><a href="/packages/stdlib/text/file-path/source/#L39" title="View source at line 39">Source</a></span></div>
<div class="doc-body">

Convert a slash-separated filesystem name to POSIX text. The root name is dot.
Every other name requires nonempty elements, no dot or parent elements, and no NUL.

</div>
</article>

<article class="doc-entry" id="v-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">relative</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-relative" title="Permalink">#</a><a href="/packages/stdlib/text/file-path/source/#L56" title="View source at line 56">Source</a></span></div>
<div class="doc-body">

Compute a lexical route from base to destination. Different roots and unmatched
parent components in the base require knowledge of the working directory.

</div>
</article>

<article class="doc-entry" id="v-split-list">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-list</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-split-list" title="Permalink">#</a><a href="/packages/stdlib/text/file-path/source/#L21" title="View source at line 21">Source</a></span></div>
<div class="doc-body">

An empty POSIX search list has no entries. Colons in nonempty lists preserve empty entries.

</div>
</article>
