# effect/file-path

Effectful filesystem path resolution and shell-pattern globbing over `effect/file`, `effect/fs`, and `text/path`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import effect/file-path</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/effect/file-path/source/">View source</a><a href="/packages/search/?q=%2Beffect/file-path">Search module</a><a href="/reference-sources/effect/file-path.cinch" download="file-path.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../data/bool.md), [data/char](../data/char.md), [data/list](../data/list.md), [data/option](../data/option.md), [data/path](../data/path.md), [data/result](../data/result.md), [data/string](../data/string.md), [effect/file](file.md), [effect/fs](fs.md), [text/path](../text/path.md).

<details class="doc-notes"><summary>Module notes</summary>

Effectful filesystem path resolution and shell-pattern globbing over
`Effect.File`, `Effect.Fs`, and `Text.Path`.

</details>

<details class="doc-synopsis" open><summary>Synopsis (3 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#v-filepath-abs">filepath-abs</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">filepath-abs</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fs/#t-Error" title="effect/fs.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-filepath-eval-symlinks">filepath-eval-symlinks</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">filepath-eval-symlinks</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fs/#t-Error" title="effect/fs.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-filepath-glob">filepath-glob</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">filepath-glob</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/path/#t-PatternError" title="text/path.PatternError">PatternError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code></li></ul>
</details>

# Values

<article class="doc-entry" id="v-filepath-abs">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">filepath-abs</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fs/#t-Error" title="effect/fs.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-filepath-abs" title="Permalink">#</a><a href="/packages/stdlib/effect/file-path/source/#L20" title="View source at line 20">Source</a></span></div>
<div class="doc-body">

Return an absolute representation of `p` by joining with `fs-getwd` when relative and lexically cleaning.

</div>
</article>

<article class="doc-entry" id="v-filepath-eval-symlinks">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">filepath-eval-symlinks</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/effect/fs/#t-Error" title="effect/fs.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-filepath-eval-symlinks" title="Permalink">#</a><a href="/packages/stdlib/effect/file-path/source/#L28" title="View source at line 28">Source</a></span></div>
<div class="doc-body">

Resolve symbolic links along `p` and return the canonical path.

</div>
</article>

<article class="doc-entry" id="v-filepath-glob">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">filepath-glob</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> [<a class="doc-type-link tok-constructor" href="/reference/09-effects-and-capabilities/" title="IO">IO</a>] <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/path/#t-PatternError" title="text/path.PatternError">PatternError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code><span class="doc-sig-links"><a href="#v-filepath-glob" title="Permalink">#</a><a href="/packages/stdlib/effect/file-path/source/#L51" title="View source at line 51">Source</a></span></div>
<div class="doc-body">

Return all filesystem paths matching shell pattern `pattern` (sorted lexically per directory).

</div>
</article>
