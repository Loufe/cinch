# data/bytes/split

Retained byte splitting, persistent producer traversals, shared pull cursors and line iteration.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/bytes/split</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/bytes/split/source/">View source</a><a href="/packages/search/?q=%2Bdata/bytes/split">Search module</a><a href="/reference-sources/data/bytes/split.cinch" download="split.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../bool.md), [data/bytes](../bytes.md), [data/bytes/utf8](utf8.md), [data/bytes/view](view.md), [data/list](../list.md), [data/machine](../machine.md), [data/nat](../nat.md), [data/option](../option.md), [data/producer](../producer.md).

<details class="doc-notes"><summary>Module notes</summary>

Retained byte splitting with explicit traversal factories, persistent producers and stateful pull cursors.
Result views share input mutations and retain the complete original allocation.
Raw separators are observed at each step; compiled separators retain their stable snapshots.

</details>

<details class="doc-synopsis"><summary>Synopsis (27 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Cursor">Cursor</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Cursor</strong></code></li><li><a class="syn-name" href="#t-Factory">Factory</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Factory</strong></code></li><li><a class="syn-name" href="#t-Mode">Mode</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Mode</strong></code></li><li><a class="syn-name" href="#t-State">State</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">State</strong></code></li><li><a class="syn-name" href="#v-lines">lines</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">lines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split">split</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-after">split-after</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-after</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-after-limit">split-after-limit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-after-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-after-seq">split-after-seq</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-after-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-close">split-close</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-close</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-split-cursor">split-cursor</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-cursor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a></code></li><li><a class="syn-name" href="#v-split-factory">split-factory</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code></li><li><a class="syn-name" href="#v-split-limit">split-limit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-next">split-next</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-next</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-producer">split-producer</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-producer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-split-seq">split-seq</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">split-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-lines">view-lines</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-lines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-lines-factory">view-lines-factory</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-lines-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code></li><li><a class="syn-name" href="#v-view-split">view-split</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-split-after">view-split-after</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-after</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-split-after-limit">view-split-after-limit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-after-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-split-after-seq">view-split-after-seq</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-after-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-split-factory">view-split-factory</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code></li><li><a class="syn-name" href="#v-view-split-limit">view-split-limit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-split-pattern">view-split-pattern</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-pattern</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-Pattern" title="data/bytes/view.Pattern">Pattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li><li><a class="syn-name" href="#v-view-split-pattern-factory">view-split-pattern-factory</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-pattern-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-Pattern" title="data/bytes/view.Pattern">Pattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code></li><li><a class="syn-name" href="#v-view-split-seq">view-split-seq</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">view-split-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Cursor">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Cursor</strong></code><span class="doc-sig-links"><a href="#t-Cursor" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L48" title="View source at line 48">Source</a></span></div>
<div class="doc-body">

A separately named stateful pull cursor; copied handles share progress and closure state.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Cursor"><code><strong class="tok-constructor">Cursor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a></code><div class="doc-child-prose">Retain a recipe and private checked position/count/status bytes, never exposed as mutable storage.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Factory">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Factory</strong></code><span class="doc-sig-links"><a href="#t-Factory" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L38" title="View source at line 38">Source</a></span></div>
<div class="doc-body">

An immutable traversal recipe retaining input, separator policy, limit and fragment placement.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Factory"><code><strong class="tok-constructor">Factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Separator</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code><div class="doc-child-prose">Store fixed view endpoints and whether trailing empty fragments are omitted for line iteration.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Mode">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Mode</strong></code><span class="doc-sig-links"><a href="#t-Mode" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L24" title="View source at line 24">Source</a></span></div>
<div class="doc-body">

Whether a separator belongs to the preceding output fragment.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Before"><code><strong class="tok-constructor">Before</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a></code><div class="doc-child-prose">Exclude each separator from its preceding fragment.</div></li><li id="k-After"><code><strong class="tok-constructor">After</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a></code><div class="doc-child-prose">Include each separator in its preceding fragment.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-State">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">State</strong></code><span class="doc-sig-links"><a href="#t-State" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L43" title="View source at line 43">Source</a></span></div>
<div class="doc-body">

Explicit persistent producer progress; advancing returns a new state without mutating this value.

</div>
</article>

# Values

<article class="doc-entry" id="v-lines">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">lines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-lines" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L208" title="View source at line 208">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent LF-line traversal over a complete fixed buffer.

</div>
</article>

<article class="doc-entry" id="v-split">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L184" title="View source at line 184">Source</a></span></div>
<div class="doc-body">

Split complete fixed buffers into retained mutable input aliases.

</div>
</article>

<article class="doc-entry" id="v-split-after">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-after</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-after" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L188" title="View source at line 188">Source</a></span></div>
<div class="doc-body">

Split complete fixed buffers after each raw delimiter.

</div>
</article>

<article class="doc-entry" id="v-split-after-limit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-after-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-after-limit" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L196" title="View source at line 196">Source</a></span></div>
<div class="doc-body">

Split complete fixed buffers after delimiters with an explicit optional maximum.

</div>
</article>

<article class="doc-entry" id="v-split-after-seq">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-after-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-after-seq" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L204" title="View source at line 204">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent delimiter-including traversal over complete fixed buffers.

</div>
</article>

<article class="doc-entry" id="v-split-close">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-close</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-split-close" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L255" title="View source at line 255">Source</a></span></div>
<div class="doc-body">

Close a separately named pull cursor; later pulls return None without reading or searching input.

</div>
</article>

<article class="doc-entry" id="v-split-cursor">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-cursor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a></code><span class="doc-sig-links"><a href="#v-split-cursor" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L238" title="View source at line 238">Source</a></span></div>
<div class="doc-body">

Begin a fresh stateful pull cursor without changing Producer replay semantics.
Copied cursor handles share progress; raw separator and input contents remain live.

</div>
</article>

<article class="doc-entry" id="v-split-factory">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code><span class="doc-sig-links"><a href="#v-split-factory" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L58" title="View source at line 58">Source</a></span></div>
<div class="doc-body">

Retain complete input and separator owners in a fresh raw-separator traversal recipe.

</div>
</article>

<article class="doc-entry" id="v-split-limit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-limit" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L192" title="View source at line 192">Source</a></span></div>
<div class="doc-body">

Split complete fixed buffers with an explicit optional maximum.

</div>
</article>

<article class="doc-entry" id="v-split-next">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-next</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Cursor" title="data/bytes/split.Cursor">Cursor</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-next" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L243" title="View source at line 243">Source</a></span></div>
<div class="doc-body">

Pull the next mutable alias, returning None after exhaustion or explicit closure on every later call.

</div>
</article>

<article class="doc-entry" id="v-split-producer">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-producer</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-producer" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L136" title="View source at line 136">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent producer traversal of a retained recipe.
Replaying this Producer follows the existing explicit-state contract and reads current mutable bytes again.

</div>
</article>

<article class="doc-entry" id="v-split-seq">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">split-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-split-seq" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L200" title="View source at line 200">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent traversal over complete input and raw separator buffers.

</div>
</article>

<article class="doc-entry" id="v-view-lines">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-lines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-lines" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L180" title="View source at line 180">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent LF-line traversal including line terminators.

</div>
</article>

<article class="doc-entry" id="v-view-lines-factory">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-lines-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code><span class="doc-sig-links"><a href="#v-view-lines-factory" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L69" title="View source at line 69">Source</a></span></div>
<div class="doc-body">

Create an LF-line recipe that includes terminators and omits a trailing empty fragment.
CR bytes are preserved; an unterminated final line is returned intact.

</div>
</article>

<article class="doc-entry" id="v-view-split">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L152" title="View source at line 152">Source</a></span></div>
<div class="doc-body">

Split into mutable aliases around each nonoverlapping raw separator.

</div>
</article>

<article class="doc-entry" id="v-view-split-after">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-after</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split-after" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L156" title="View source at line 156">Source</a></span></div>
<div class="doc-body">

Split after each nonoverlapping raw separator, retaining it in the preceding alias.

</div>
</article>

<article class="doc-entry" id="v-view-split-after-limit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-after-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split-after-limit" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L164" title="View source at line 164">Source</a></span></div>
<div class="doc-body">

Split after separators with an explicit optional maximum and an unsplit final remainder.

</div>
</article>

<article class="doc-entry" id="v-view-split-after-seq">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-after-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split-after-seq" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L172" title="View source at line 172">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent producer that includes each delimiter in its preceding fragment.

</div>
</article>

<article class="doc-entry" id="v-view-split-factory">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code><span class="doc-sig-links"><a href="#v-view-split-factory" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L54" title="View source at line 54">Source</a></span></div>
<div class="doc-body">

Create a reusable recipe without reading input or separator contents.
None means unlimited; Some zero yields nothing; the final limited fragment is the unsplit remainder.

</div>
</article>

<article class="doc-entry" id="v-view-split-limit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split-limit" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L160" title="View source at line 160">Source</a></span></div>
<div class="doc-body">

Split with an explicit optional maximum and an unsplit final remainder.

</div>
</article>

<article class="doc-entry" id="v-view-split-pattern">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-pattern</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-Pattern" title="data/bytes/view.Pattern">Pattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split-pattern" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L176" title="View source at line 176">Source</a></span></div>
<div class="doc-body">

Materialize fragments using an explicitly stable compiled separator sep-view.

</div>
</article>

<article class="doc-entry" id="v-view-split-pattern-factory">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-pattern-factory</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Mode" title="data/bytes/split.Mode">Mode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-Pattern" title="data/bytes/view.Pattern">Pattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-Factory" title="data/bytes/split.Factory">Factory</a></code><span class="doc-sig-links"><a href="#v-view-split-pattern-factory" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L64" title="View source at line 64">Source</a></span></div>
<div class="doc-body">

Create a recipe with an explicitly stable compiled separator; input bytes remain live aliases.

</div>
</article>

<article class="doc-entry" id="v-view-split-seq">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">view-split-seq</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/producer/#t-Producer" title="data/producer.Producer">Producer</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/split/#t-State" title="data/bytes/split.State">State</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/view/#t-View" title="data/bytes/view.View">View</a></code><span class="doc-sig-links"><a href="#v-view-split-seq" title="Permalink">#</a><a href="/packages/stdlib/data/bytes/split/source/#L168" title="View source at line 168">Source</a></span></div>
<div class="doc-body">

Begin a fresh persistent raw-separator producer, observing input and delimiter changes at each step.

</div>
</article>
