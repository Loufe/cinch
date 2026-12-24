# text/xml/path

Wireform's XPath subset and context-preserving XML cursors.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/xml/path</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/xml/path/source/">View source</a><a href="/packages/search/?q=%2Btext/xml/path">Search module</a><a href="/reference-sources/text/xml/path.cinch" download="path.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/semigroup](../../algebra/semigroup.md), [data/char](../../data/char.md), [data/list](../../data/list.md), [data/nat](../../data/nat.md), [data/result](../../data/result.md), [data/string](../../data/string.md), [text/scan](../scan.md), [text/xml](../xml.md), [text/xml/value](value.md).

<details class="doc-notes"><summary>Module notes</summary>

Wireform's XPath subset and context-preserving XML cursors.

</details>

<details class="doc-synopsis" open><summary>Synopsis (15 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Cursor">Cursor</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Cursor</strong></code></li><li><a class="syn-name" href="#t-PathStep">PathStep</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">PathStep</strong></code></li><li><a class="syn-name" href="#v-cursor">cursor</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-cursor-ancestors">cursor-ancestors</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-ancestors</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-cursor-children">cursor-children</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-children</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-cursor-descendants">cursor-descendants</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-descendants</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-cursor-following">cursor-following</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-following</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-cursor-node">cursor-node</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-node</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a></code></li><li><a class="syn-name" href="#v-cursor-parent">cursor-parent</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-parent</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-cursor-preceding">cursor-preceding</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cursor-preceding</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-normalize-space">normalize-space</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">normalize-space</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-parse-path">parse-path</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a>)</code></li><li><a class="syn-name" href="#v-query">query</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">query</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a></code></li><li><a class="syn-name" href="#v-query-cursors">query-cursors</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">query-cursors</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-query-path">query-path</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">query-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a>)</code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Cursor">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Cursor</strong></code><span class="doc-sig-links"><a href="#t-Cursor" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L22" title="View source at line 22">Source</a></span></div>
<div class="doc-body">

A node, its parent cursor, and sibling context in both directions.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Cursor"><code><strong class="tok-constructor">Cursor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li><li id="k-XmlCursorEnd"><code><strong class="tok-constructor">XmlCursorEnd</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-PathStep">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">PathStep</strong></code><span class="doc-sig-links"><a href="#t-PathStep" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L86" title="View source at line 86">Source</a></span></div>
<div class="doc-body">

A step of Wireform's XPath subset. Positions are one-based.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Child"><code><strong class="tok-constructor">Child</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li><li id="k-Descendant"><code><strong class="tok-constructor">Descendant</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li><li id="k-AttributePath"><code><strong class="tok-constructor">AttributePath</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li><li id="k-Position"><code><strong class="tok-constructor">Position</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li><li id="k-Equals"><code><strong class="tok-constructor">Equals</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li><li id="k-Self"><code><strong class="tok-constructor">Self</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li><li id="k-Parent"><code><strong class="tok-constructor">Parent</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a></code></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-cursor">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L27" title="View source at line 27">Source</a></span></div>
<div class="doc-body">

Construct a cursor at the root of a query.

</div>
</article>

<article class="doc-entry" id="v-cursor-ancestors">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-ancestors</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor-ancestors" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L68" title="View source at line 68">Source</a></span></div>
<div class="doc-body">

All ancestor cursors, nearest first.

</div>
</article>

<article class="doc-entry" id="v-cursor-children">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-children</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor-children" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L39" title="View source at line 39">Source</a></span></div>
<div class="doc-body">

Direct children, including non-element nodes.

</div>
</article>

<article class="doc-entry" id="v-cursor-descendants">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-descendants</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor-descendants" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L74" title="View source at line 74">Source</a></span></div>
<div class="doc-body">

All descendant cursors in preorder.

</div>
</article>

<article class="doc-entry" id="v-cursor-following">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-following</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor-following" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L55" title="View source at line 55">Source</a></span></div>
<div class="doc-body">

All following siblings in document order.

</div>
</article>

<article class="doc-entry" id="v-cursor-node">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-node</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a></code><span class="doc-sig-links"><a href="#v-cursor-node" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L31" title="View source at line 31">Source</a></span></div>
<div class="doc-body">

Read the selected node.

</div>
</article>

<article class="doc-entry" id="v-cursor-parent">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-parent</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor-parent" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L35" title="View source at line 35">Source</a></span></div>
<div class="doc-body">

The cursor of the containing element.

</div>
</article>

<article class="doc-entry" id="v-cursor-preceding">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cursor-preceding</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-cursor-preceding" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L61" title="View source at line 61">Source</a></span></div>
<div class="doc-body">

All preceding siblings, nearest first.

</div>
</article>

<article class="doc-entry" id="v-normalize-space">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">normalize-space</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-normalize-space" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L273" title="View source at line 273">Source</a></span></div>
<div class="doc-body">

Collapse whitespace runs and remove leading and trailing whitespace.

</div>
</article>

<article class="doc-entry" id="v-parse-path">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a>)</code><span class="doc-sig-links"><a href="#v-parse-path" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L96" title="View source at line 96">Source</a></span></div>
<div class="doc-body">

Parse slash-separated names, descendant axes and bracket predicates.

</div>
</article>

<article class="doc-entry" id="v-query">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">query</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a></code><span class="doc-sig-links"><a href="#v-query" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L195" title="View source at line 195">Source</a></span></div>
<div class="doc-body">

Evaluate a path relative to a value.

</div>
</article>

<article class="doc-entry" id="v-query-cursors">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">query-cursors</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-PathStep" title="text/xml/path.PathStep">PathStep</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/path/#t-Cursor" title="text/xml/path.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-query-cursors" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L191" title="View source at line 191">Source</a></span></div>
<div class="doc-body">

Query from an existing cursor and retain the result contexts.

</div>
</article>

<article class="doc-entry" id="v-query-path">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">query-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/value/#t-Node" title="text/xml/value.Node">Node</a>)</code><span class="doc-sig-links"><a href="#v-query-path" title="Permalink">#</a><a href="/packages/stdlib/text/xml/path/source/#L199" title="View source at line 199">Source</a></span></div>
<div class="doc-body">

Parse and evaluate a path string.

</div>
</article>
