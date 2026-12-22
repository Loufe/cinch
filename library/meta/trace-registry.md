# meta/trace-registry

A rule that builds a typed trace registry from the codec instances a module declares.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/trace-registry</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/trace-registry/source/">View source</a><a href="/packages/search/?q=%2Bmeta/trace-registry">Search module</a><a href="/reference-sources/meta/trace-registry.cinch" download="trace-registry.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/list](../data/list.md), [data/option](../data/option.md), [data/reflect](../data/reflect.md), [data/serde](../data/serde.md), [data/symbol](../data/symbol.md), [data/trace](../data/trace.md), [effect/throw](../effect/throw.md), [meta/ast](ast.md), [meta/compiler](compiler.md), [meta/derive](derive.md).

<details class="doc-notes"><summary>Module notes</summary>

Build a typed registry from paired codec instances declared in a
module. The importing module owns the two rules and the names they emit.

  meta rule derive-payloads = do
    i <- codecs current-module
    insert compiler/OpenVariant (variant i)
    insert compiler/InstanceDecl (decl/here (writer i))
    insert compiler/InstanceDecl (decl/here (reader i))

  meta rule register = do
    xs <- sort-by (.symbol) (codecs current-module)
    insert compiler/ValueDecl (decl/here (registry-decl 'registry xs))

Import meta/compiler (decl) alongside this module. The wire key selects
a decoder. Only the matching constructor exposes its typed contents.

</details>
