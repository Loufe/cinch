# text/csv

CSV parsing/rendering with explicit field, record, and malformed-input handling.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/csv</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/csv/source/">View source</a><a href="/packages/search/?q=%2Btext/csv">Search module</a><a href="/reference-sources/text/csv.cinch" download="csv.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../data/bool.md), [data/char](../data/char.md), [data/list](../data/list.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/option](../data/option.md), [data/result](../data/result.md), [data/string](../data/string.md), [text/lex](lex.md), [text/parse](parse.md), [text/show](show.md).

<details class="doc-notes"><summary>Module notes</summary>

Text.Csv: RFC 4180 comma-separated text in, rows of fields out, and
back out again.

Module scheme (design/base-library.md): `Text.*` is conversion to and
from String/Bytes, so the Ruby `CSV` family (PORT in
design/stdlib-parity-ruby.md, the P37 serialization-breadth slice)
lands here as a text codec in the shape of `Text.Json`: a scanner over
the source plus a total printer, carrying the P30 toolkit's error
vocabulary (`Text.Lex`'s `Span`, `Text.Parse`'s `ParseError` and its
megaparsec-style rendering) so a CSV failure renders exactly as a
grammar failure does. A row is `List String`; a document is
`List (List String)`. The identifiers are dash style per D106.

WHY THE LEXED TOKEN STREAM IS NOT THE INPUT (reported): in CSV the
structure lives inside the tokens, not between them. A quoted field
may contain the delimiter, the row terminator and doubled quotation
marks, so `Text.Lex` would have to be taught the CSV rules before it
could tokenize one row (and its escape vocabulary is the wrong one for
a data file). The scanner here reads the source scalars directly and
keeps every rule of the dialect explicit, the same choice `Text.Json`
makes and for the same reason.

THE DIALECT (the whole of it): RFC 4180 with the row terminator
relaxed to LF or CRLF (RFC 4180 writes CRLF; the bare LF spelling is
accepted and `csv-print` writes LF, matching Ruby's default
`row_sep`). Fields are separated by one comma (44) and records by a
row terminator. A field may be quoted with quotation marks (34);
inside a quoted field a quotation mark stands for itself when
doubled, and the delimiter, CR and LF are literal scalars and are
never normalized (so `csv-parse` of `csv-print` is exact, unlike
Ruby's universal-newline translation of CRLF inside a quoted field).
Outside a quoted field only the delimiter, the terminator and the
quotation mark are special. An empty field is legal anywhere. Empty
text is a document with no rows; one terminator trailing the last row
does not open a further row, while a terminator between two rows does
(so "a\n\n" is the two rows `[a]` and `[""]`). A header is just the
first row: `csv-parse-with-headers` keys the remaining rows by it.

THE LAWS (what the tests hold this module to):
  round trip: `csv-parse (csv-print rows)` is `Ok rows` for every
    document whose rows each have at least one field;
  canonical fixed point: `csv-print` emits minimal quoting and LF
    terminators, so once printed a document is already canonical:
    `csv-print (rows-of (csv-parse (csv-print rows)))` is
    `csv-print rows` (print, parse and print again is the same text);
  total printing: every `List (List String)` prints, with no error
    case.

NAMED REFUSALS (each is a `CsvError` variant or a rule of the dialect
above, never a silent gap):
  `col_sep` (Ruby's delimiter option): the delimiter is the comma and
    is fixed; no other delimiter parses, so there is no "wrong
    delimiter" error to report;
  `converters` (Ruby's coercion of field text to Integer, Float,
    Date, ...): a field is `String` and nothing else; typing fields is
    the consumer's `Text.Codec` step (A6), not the scanner's;
  encoding handling: the input is a `String`, so it is already decoded
    scalars and there is no malformed-byte case to report. Ruby's
    transcoding has no counterpart here, a leading U+FEFF is field
    text rather than a byte-order mark (the module does not strip it),
    and a CRLF inside a quoted field stays CRLF;
  `liberal_parsing`: a quotation mark in an unquoted field
    (`CsvStrayQuote`) and text after a closing quotation mark
    (`CsvTextAfterQuote`) are refused, as Ruby's default is;
  a lone CR (`CsvBareCarriageReturn`): the terminator is LF or CRLF;
  ragged header keying (`CsvRowArity`): every row
    `csv-parse-with-headers` keys must have the header's field count
    (Ruby pads the short row with nil, which invents data);
  an unterminated quoted field (`CsvUnterminatedQuote`), reported at
    the quotation mark that opened it.

A zero-field row is outside the dialect, not a bug: RFC 4180's
`record = field *(COMMA field)` has no such production, and an empty
data row is one empty field. So the round-trip law above is stated
over rows with at least one field; `csv-print` of a zero-field row is
still total (it prints the terminator alone, which reads back as one
empty field).

</details>

<details class="doc-synopsis" open><summary>Synopsis (8 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Error">Error</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code></li><li><a class="syn-name" href="#v-error-message">error-message</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">error-message</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-error-span">error-span</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">error-span</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a></code></li><li><a class="syn-name" href="#v-error-to-parse-error">error-to-parse-error</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">error-to-parse-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/parse/#t-Error" title="text/parse.Error">Error</a></code></li><li><a class="syn-name" href="#v-parse">parse</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>))</code></li><li><a class="syn-name" href="#v-parse-with-headers">parse-with-headers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-with-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)))</code></li><li><a class="syn-name" href="#v-print">print</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">print</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-render-error">render-error</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Error">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code><span class="doc-sig-links"><a href="#t-Error" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L105" title="View source at line 105">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Constructors</h4><ul><li id="k-UnterminatedQuote"><code><strong class="tok-constructor">UnterminatedQuote</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a></code></li><li id="k-StrayQuote"><code><strong class="tok-constructor">StrayQuote</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a></code></li><li id="k-TextAfterQuote"><code><strong class="tok-constructor">TextAfterQuote</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a></code></li><li id="k-BareCarriageReturn"><code><strong class="tok-constructor">BareCarriageReturn</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a></code></li><li id="k-RowArity"><code><strong class="tok-constructor">RowArity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a></code></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-error-message">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">error-message</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-error-message" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L123" title="View source at line 123">Source</a></span></div>
<div class="doc-body">

The diagnostic line for a variant: what was refused, and (for the
arity case) both counts, since the row alone does not say which
side moved.

</div>
</article>

<article class="doc-entry" id="v-error-span">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">error-span</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/lex/token/#t-Span" title="text/lex/token.Span">Span</a></code><span class="doc-sig-links"><a href="#v-error-span" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L112" title="View source at line 112">Source</a></span></div>
</article>

<article class="doc-entry" id="v-error-to-parse-error">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">error-to-parse-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/parse/#t-Error" title="text/parse.Error">Error</a></code><span class="doc-sig-links"><a href="#v-error-to-parse-error" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L137" title="View source at line 137">Source</a></span></div>
<div class="doc-body">

Every variant is a fancy error at its own span (nothing is an
`EUnexpected`: the scanner's refusals are statements about the
dialect, not a missing token).

</div>
</article>

<article class="doc-entry" id="v-parse">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>))</code><span class="doc-sig-links"><a href="#v-parse" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L227" title="View source at line 227">Source</a></span></div>
</article>

<article class="doc-entry" id="v-parse-with-headers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-with-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)))</code><span class="doc-sig-links"><a href="#v-parse-with-headers" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L235" title="View source at line 235">Source</a></span></div>
<div class="doc-body">

The header is the first row; every later row is keyed by it as
(name, field) pairs in header order. A document with no rows has no
header and no keyed rows.

</div>
</article>

<article class="doc-entry" id="v-print">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">print</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-print" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L380" title="View source at line 380">Source</a></span></div>
<div class="doc-body">

The document's pieces are collected and flattened once: nesting
`string-concat` would re-copy the rest of the document at every row
and field.

</div>
</article>

<article class="doc-entry" id="v-render-error">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/csv/#t-Error" title="text/csv.Error">Error</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-render-error" title="Permalink">#</a><a href="/packages/stdlib/text/csv/source/#L143" title="View source at line 143">Source</a></span></div>
<div class="doc-body">

The megaparsec-style rendering: the error against the source it
came from (`Text.Parse.render-bundle`), the shape a grammar failure
renders in.

</div>
</article>
