# text/scan

Scanning primitives over input text and the shared position/error vocabulary.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/scan</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/scan/source/">View source</a><a href="/packages/search/?q=%2Btext/scan">Search module</a><a href="/reference-sources/text/scan.cinch" download="scan.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../data/bool.md), [data/bytes](../data/bytes.md), [data/char](../data/char.md), [data/list](../data/list.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/option](../data/option.md), [data/result](../data/result.md), [data/string](../data/string.md), [data/wide](../data/wide.md).

<details class="doc-notes"><summary>Module notes</summary>

Text.Scan: the literal-string scanning and formatting utilities
(the Ruby String surface, redesigned where our principles say so).

All scanning operates directly on UTF-8 `Bytes` with unboxed `I64`/`U64`
indices and 128-bit SIMD acceleration (Muła's first+last byte substring
filter, SIMD single-byte scan, SIMD UTF-8 non-continuation scalar counting,
and SIMD ASCII case mapping). Every in-place buffer mutation threads the
destination buffer strictly through `%1` linear ownership (`Bytes %1 -> ... -> Bytes`)
so Cinch's static usage checker proves single-owner non-aliased mutation on
every control-flow path.

SCANNING (the subject-last argument order throughout: the needle,
separator or pattern names what happens, the subject is last):
  `string-index-of` / `string-contains` / `string-starts-with` /
  `string-ends-with` over scalar indices; `string-char-index-of`
  for a single scalar; `string-split-on` (an empty separator splits
  into single scalars, Ruby's `split("")`); `string-join`;
  `string-lines` (splits at LF; a single trailing empty line is
  dropped) and its inverse `string-unlines` (each line followed by
  LF); `string-words` (ASCII whitespace runs) and its inverse
  `string-unwords` (single-space join); `string-take` /
  `string-drop` / `string-split-at` cutting at a scalar count, and
  `string-take-while` / `string-drop-while` cutting at a scalar
  predicate. Prefix and suffix tests ARE `string-starts-with` /
  `string-ends-with` (no separate `is-prefix-of` spelling).

FORMATTING: `format` is the template interpolation (`{}` consumes
  the next argument in order, `{{` and `}}` are literal braces;
  this replaces sprintf-style `%` formatting on purpose: the
  arguments' types do the rendering through `Text.Show`).
  `string-pad-left` / `string-pad-right` / `string-center` pad to
  a scalar width with spaces; `string-strip` / `string-lstrip` /
  `string-rstrip` / `string-chomp` / `string-chop` trim; the case
  family maps ASCII letters only. The regex-driven scanning family
  (scan, split, replace) rides the engine in `Text.Regex`.

UNICODE SCOPE, named honestly at the UTF-8 layers' boundary:
every operation here is scalar-value aware (indices are scalar
indices, lengths are scalar counts, slices cut at scalar
boundaries). What is NOT here: canonical normalization
(NFC/NFD/NFKC/NFKD) and grapheme clusters (the UTF-8 machinery
carries no Unicode character database), Unicode or locale-aware
case mapping (`string-upcase-ascii` and friends map A-Z/a-z only
and leave every other scalar untouched), and non-ASCII whitespace
classes. `string-normalize-newlines` is the one normalization
provided: CRLF and lone CR line endings fold to LF.

</details>

<details class="doc-synopsis"><summary>Synopsis (31 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-FormatError">FormatError</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">FormatError</strong></code></li><li><a class="syn-name" href="#v-format">format</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">format</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-join">join</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">join</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-render-format-error">render-format-error</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-format-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-capitalize-ascii">string-capitalize-ascii</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-capitalize-ascii</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-center">string-center</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-center</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-char-index-of">string-char-index-of</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-char-index-of</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-string-chomp">string-chomp</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-chomp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-chop">string-chop</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-chop</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-contains">string-contains</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-contains</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-string-downcase-ascii">string-downcase-ascii</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-downcase-ascii</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-drop">string-drop</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-drop</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-drop-while">string-drop-while</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-drop-while</strong>: (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-ends-with">string-ends-with</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-ends-with</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-string-index-of">string-index-of</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-index-of</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><a class="syn-name" href="#v-string-lines">string-lines</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-lines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-lstrip">string-lstrip</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-lstrip</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-normalize-newlines">string-normalize-newlines</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-normalize-newlines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-pad-left">string-pad-left</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-pad-left</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-pad-right">string-pad-right</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-pad-right</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-rstrip">string-rstrip</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-rstrip</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-split-at">string-split-at</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-split-at</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code></li><li><a class="syn-name" href="#v-string-split-on">string-split-on</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-split-on</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-starts-with">string-starts-with</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-starts-with</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-string-strip">string-strip</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-strip</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-take">string-take</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-take</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-take-while">string-take-while</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-take-while</strong>: (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-unlines">string-unlines</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-unlines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-unwords">string-unwords</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-unwords</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-upcase-ascii">string-upcase-ascii</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-upcase-ascii</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-string-words">string-words</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">string-words</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-FormatError">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">FormatError</strong></code><span class="doc-sig-links"><a href="#t-FormatError" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L745" title="View source at line 745">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Constructors</h4><ul><li id="k-MissingFormatArgument"><code><strong class="tok-constructor">MissingFormatArgument</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a></code></li><li id="k-UnusedFormatArgument"><code><strong class="tok-constructor">UnusedFormatArgument</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a></code></li><li id="k-UnmatchedFormatBrace"><code><strong class="tok-constructor">UnmatchedFormatBrace</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a></code></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-format">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">format</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-format" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L756" title="View source at line 756">Source</a></span></div>
</article>

<article class="doc-entry" id="v-join">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">join</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-join" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L296" title="View source at line 296">Source</a></span></div>
<div class="doc-body">

Join with a separator between every pair (tail-recursive, O(1) stack).

</div>
</article>

<article class="doc-entry" id="v-render-format-error">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-format-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/scan/#t-FormatError" title="text/scan.FormatError">FormatError</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-render-format-error" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L750" title="View source at line 750">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-capitalize-ascii">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-capitalize-ascii</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-capitalize-ascii" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L659" title="View source at line 659">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-center">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-center</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-center" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L686" title="View source at line 686">Source</a></span></div>
<div class="doc-body">

Center in `w` scalars; the extra space of an odd pad goes right.

</div>
</article>

<article class="doc-entry" id="v-string-char-index-of">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-char-index-of</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-string-char-index-of" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L232" title="View source at line 232">Source</a></span></div>
<div class="doc-body">

The scalar index of the first occurrence of a single scalar.

</div>
</article>

<article class="doc-entry" id="v-string-chomp">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-chomp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-chomp" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L560" title="View source at line 560">Source</a></span></div>
<div class="doc-body">

Drop one trailing line ending: LF, CRLF or CR.

</div>
</article>

<article class="doc-entry" id="v-string-chop">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-chop</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-chop" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L582" title="View source at line 582">Source</a></span></div>
<div class="doc-body">

Drop the last scalar (walks back over at most 3 UTF-8 continuation bytes).

</div>
</article>

<article class="doc-entry" id="v-string-contains">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-contains</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-string-contains" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L228" title="View source at line 228">Source</a></span></div>
<div class="doc-body">

Test for a literal substring in the immutable UTF-8 backing.

</div>
</article>

<article class="doc-entry" id="v-string-downcase-ascii">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-downcase-ascii</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-downcase-ascii" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L650" title="View source at line 650">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-drop">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-drop</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-drop" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L419" title="View source at line 419">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-drop-while">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-drop-while</strong>: (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-drop-while" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L493" title="View source at line 493">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-ends-with">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-ends-with</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-string-ends-with" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L240" title="View source at line 240">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-index-of">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-index-of</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code><span class="doc-sig-links"><a href="#v-string-index-of" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L222" title="View source at line 222">Source</a></span></div>
<div class="doc-body">

The scalar index where the needle first occurs. An empty needle occurs at zero.

</div>
</article>

<article class="doc-entry" id="v-string-lines">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-lines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-lines" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L309" title="View source at line 309">Source</a></span></div>
<div class="doc-body">

The lines of a string: the segments between LF scalars, with one
trailing empty segment dropped when the string ends in LF (an
empty string has no lines).

</div>
</article>

<article class="doc-entry" id="v-string-lstrip">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-lstrip</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-lstrip" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L539" title="View source at line 539">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-normalize-newlines">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-normalize-newlines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-normalize-newlines" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L702" title="View source at line 702">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-pad-left">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-pad-left</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-pad-left" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L675" title="View source at line 675">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-pad-right">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-pad-right</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-pad-right" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L680" title="View source at line 680">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-rstrip">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-rstrip</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-rstrip" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L549" title="View source at line 549">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-split-at">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-split-at</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code><span class="doc-sig-links"><a href="#v-string-split-at" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L398" title="View source at line 398">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-split-on">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-split-on</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-split-on" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L247" title="View source at line 247">Source</a></span></div>
<div class="doc-body">

Split at every occurrence of the separator (the separators are
removed). Trailing empty pieces are dropped (Ruby's default) and
an empty separator splits into single-scalar strings (Ruby's
`split("")`).

</div>
</article>

<article class="doc-entry" id="v-string-starts-with">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-starts-with</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-string-starts-with" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L237" title="View source at line 237">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-strip">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-strip</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-strip" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L528" title="View source at line 528">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-take">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-take</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-take" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L409" title="View source at line 409">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-take-while">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-take-while</strong>: (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-take-while" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L482" title="View source at line 482">Source</a></span></div>
</article>

<article class="doc-entry" id="v-string-unlines">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-unlines</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-unlines" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L351" title="View source at line 351">Source</a></span></div>
<div class="doc-body">

The inverse of `string-lines`: every line followed by LF (tail-recursive).

</div>
</article>

<article class="doc-entry" id="v-string-unwords">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-unwords</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-unwords" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L360" title="View source at line 360">Source</a></span></div>
<div class="doc-body">

The inverse of `string-words`: a single space between elements.

</div>
</article>

<article class="doc-entry" id="v-string-upcase-ascii">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-upcase-ascii</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-upcase-ascii" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L641" title="View source at line 641">Source</a></span></div>
<div class="doc-body">

ASCII case mapping only (the honest boundary: no Unicode case
data exists in the UTF-8 layers).

</div>
</article>

<article class="doc-entry" id="v-string-words">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">string-words</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-string-words" title="Permalink">#</a><a href="/packages/stdlib/text/scan/source/#L322" title="View source at line 322">Source</a></span></div>
<div class="doc-body">

The whitespace-separated words (ASCII whitespace runs delimit).

</div>
</article>
