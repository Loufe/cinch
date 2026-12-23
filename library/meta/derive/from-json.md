# meta/derive/from-json

The deriver behind `deriving (FromJSON)`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/derive/from-json</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/derive/from-json/source/">View source</a><a href="/packages/search/?q=%2Bmeta/derive/from-json">Search module</a><a href="/reference-sources/meta/derive/from-json.cinch" download="from-json.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../../data/core.md), [data/list](../../data/list.md), [data/reflect](../../data/reflect.md), [data/result](../../data/result.md), [data/string](../../data/string.md), [data/symbol](../../data/symbol.md), [meta/ast](../ast.md), [meta/attr/json](../attr/json.md), [meta/compiler](../compiler.md), [meta/derive](../derive.md), [meta/derive/json-layout](json-layout.md), [relation/eq](../../relation/eq.md), [text/json/generic](../../text/json/generic.md), [text/json/types](../../text/json/types.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Derive.FromJson: the deriver behind `deriving (FromJSON)`
(design/relational-metaprogramming-proposal.md section 14.2).

The derived instance parses what the derived `ToJSON` writes under the
same `#[json(...)]` options (meta/attr/json): a record from
an object of its fields, a constructor of one field from that field,
one of several from an array of them, and a type of several
constructors by its tag:

  data Shape | Circle: Int -> Shape | Dot: Shape deriving (FromJSON)

  instance FromJSON_Shape: FromJSON Shape
    parse-json v = with-object "Shape" (\obj ->
      parser-bind (explicit-parse-field parse-json obj "tag") (\tag ->
        if json-str-eq tag "Circle" then
          parser-bind (explicit-parse-field parser-pure obj "contents") (\cv ->
            parser-bind (parse-json cv) (\g0 -> parser-pure (Circle g0)))
        else if json-str-eq tag "Dot" then parser-pure Dot
        else parser-fail (string-concat "unknown constructor tag for Shape: " tag))) v

A record's fields and an array's elements are parsed in one
`MkParser` over the path, each field's failure returned as it is. The
instance context asks `FromJSON` of each parameter a field needs it of
(`derived-constraints`).

</details>
