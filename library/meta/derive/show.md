# meta/derive/show

The deriver behind `deriving (Show)`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/derive/show</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/derive/show/source/">View source</a><a href="/packages/search/?q=%2Bmeta/derive/show">Search module</a><a href="/reference-sources/meta/derive/show.cinch" download="show.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../../data/core.md), [data/list](../../data/list.md), [data/reflect](../../data/reflect.md), [data/string](../../data/string.md), [data/symbol](../../data/symbol.md), [meta/ast](../ast.md), [meta/compiler](../compiler.md), [meta/derive](../derive.md), [relation/eq](../../relation/eq.md), [text/show](../../text/show.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Derive.Show: the deriver behind `deriving (Show)`
(design/relational-metaprogramming-proposal.md section 14.2).

A value shows as the source that builds it: a constructor without
fields by its name (`Red`, or `Marker {}` for an empty record), a
positional constructor in parentheses with each field shown
(`(Seg 1 2)`), and a record with each field named
(`Point { x = 1, y = 2 }`):

  instance Show_Shape: Show Shape
    show x = case x of
      Dot -> "Dot"
      Seg g0 g1 -> string-concat-all ["(Seg", " ", show g0, " ", show g1, ")"]

A type with no constructors has no values to show. The instance
context asks `Show` of each parameter a field needs it of
(`derived-constraints`).

</details>
