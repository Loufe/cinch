# meta/derive/eq

The deriver behind `deriving (Eq)`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/derive/eq</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/derive/eq/source/">View source</a><a href="/packages/search/?q=%2Bmeta/derive/eq">Search module</a><a href="/reference-sources/meta/derive/eq.cinch" download="eq.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../../data/core.md), [data/list](../../data/list.md), [data/reflect](../../data/reflect.md), [data/symbol](../../data/symbol.md), [meta/ast](../ast.md), [meta/compiler](../compiler.md), [meta/derive](../derive.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Derive.Eq: the deriver behind `deriving (Eq)`
(design/relational-metaprogramming-proposal.md section 14.2).

Two values are equal when they are built by the same constructor from
equal fields, compared left to right:

  instance Eq_Shape: Eq Shape
    (==) x y = case (x, y) of
      (Dot, Dot) -> True
      (Seg a0 a1, Seg b0 b1) -> if a0 == b0 then (if a1 == b1 then True else False) else False
      _ -> False
    (/=) x y = if x == y then False else True

A type with no constructors has nothing to compare, so its values are
all equal. The instance context asks `Eq` of each parameter a field
needs it of (`derived-constraints`).

</details>
