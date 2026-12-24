# meta/ast

Builders for the syntax a deriver assembles.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/ast</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/ast/source/">View source</a><a href="/packages/search/?q=%2Bmeta/ast">Search module</a><a href="/reference-sources/meta/ast.cinch" download="ast.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../data/core.md), [data/list](../data/list.md), [data/option](../data/option.md), [data/string](../data/string.md), [data/symbol](../data/symbol.md), [relation/eq](../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Ast: builders for the pieces of syntax a deriver assembles
(design/relational-metaprogramming-proposal.md section 2.4).

Each builder returns untyped syntax, checked where it lands: an
`ExprAst` is an expression or, spliced where a pattern belongs, the
pattern it spells, and an `AltAst` is one `case` alternative for a
`$(#alts ...)` slot. A rule imports the module under its qualifier:

  import meta/ast as ast

  meta eq-alt: MetaCtors -> AltAst
  meta eq-alt c =
    let n = list-length c.arg_types in
    ast/alt (ast/tuple (ast/pat-ctor (intern c.name) (ast/vars "a" n)) (ast/pat-ctor (intern c.name) (ast/vars "b" n)))
      (quote-value { True })

Names a builder makes (`ast/var "x"`) are not renamed by hygiene: a
pattern binds them and a body built separately reads them.

</details>
