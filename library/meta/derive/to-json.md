# meta/derive/to-json

The deriver behind `deriving (ToJSON)`.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/derive/to-json</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/derive/to-json/source/">View source</a><a href="/packages/search/?q=%2Bmeta/derive/to-json">Search module</a><a href="/reference-sources/meta/derive/to-json.cinch" download="to-json.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/core](../../data/core.md), [data/list](../../data/list.md), [data/reflect](../../data/reflect.md), [data/result](../../data/result.md), [data/symbol](../../data/symbol.md), [meta/ast](../ast.md), [meta/attr/json](../attr/json.md), [meta/compiler](../compiler.md), [meta/derive](../derive.md), [meta/derive/json-layout](json-layout.md), [relation/eq](../../relation/eq.md), [text/json/generic](../../text/json/generic.md), [text/json/types](../../text/json/types.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Derive.ToJson: the deriver behind `deriving (ToJSON)`
(design/relational-metaprogramming-proposal.md section 14.2).

The derived instance builds a value's JSON both as a `Value` and as a
streaming `Encoding`, one alternative per constructor, encoded as the
type's `#[json(...)]` options say (meta/attr/json):

  #[json(field_label = "snake_case")]
  data Point = { coord-x: Int, coord-y: Int } deriving (ToJSON)

  instance ToJSON_Point: ToJSON Point
    to-json x = case x of
      Point g0 g1 -> object (Cons (Pair "coord_x" (to-json g0)) (Cons (Pair "coord_y" (to-json g1)) Nil))
    to-encoding x = case x of
      Point g0 g1 -> pairs (json-series-cons "coord_x" g0 (json-series-cons "coord_y" g1 SeriesNil))

A record is an object of its fields, a constructor of one field that
field, and one of several fields an array of them. A type of several
constructors tags each (`{"tag": "Circle", "contents": 3}` by default).
The instance context asks `ToJSON` of each parameter a field needs it
of (`derived-constraints`).

</details>
