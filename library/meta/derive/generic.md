# meta/derive/generic

The deriver behind `deriving (Generic)`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/derive/generic</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/derive/generic/source/">View source</a><a href="/packages/search/?q=%2Bmeta/derive/generic">Search module</a><a href="/reference-sources/meta/derive/generic.cinch" download="generic.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../../data/core.md), [data/generic](../../data/generic.md), [data/list](../../data/list.md), [data/option](../../data/option.md), [data/reflect](../../data/reflect.md), [meta/ast](../ast.md), [meta/compiler](../compiler.md), [meta/derive](../derive.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Derive.Generic: the deriver behind `deriving (Generic)`
(design/relational-metaprogramming-proposal.md section 14.2).

The derived instance answers `datatype-info` with the type's flat
`DatatypeInfo`: its name and module, whether it is a record or a
transparent wrapper, its parameters, and each constructor with its
fields' names and types. A `deriving (Generic)` clause loads this
module and activates its rule.

</details>
