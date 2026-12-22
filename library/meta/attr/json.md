# meta/attr/json

The `#[json(...)]` attribute: the options of the ToJSON and FromJSON derivers.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import meta/attr/json</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/meta/attr/json/source/">View source</a><a href="/packages/search/?q=%2Bmeta/attr/json">Search module</a><a href="/reference-sources/meta/attr/json.cinch" download="json.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../../data/bool.md), [data/char](../../data/char.md), [data/core](../../data/core.md), [data/list](../../data/list.md), [data/option](../../data/option.md), [data/reflect](../../data/reflect.md), [data/result](../../data/result.md), [data/string](../../data/string.md), [meta/compiler](../compiler.md), [relation/eq](../../relation/eq.md).

<details class="doc-notes"><summary>Module notes</summary>

Meta.Attr.Json: the `#[json(...)]` attribute, the options of the
`ToJSON` and `FromJSON` derivers (design/relational-metaprogramming-proposal.md
section 14.2).

A type's `#[json(...)]` configures how its derived instances encode it,
every option optional, later attributes overriding earlier ones:

  #[json(field_label = "snake_case", drop_prefix = "usr", omit_nothing)]
  data User = { usrFirstName: String, usrNick: Option String }
    deriving (ToJSON, FromJSON)

  field_label, constructor_tag    "identity", "snake_case", "camel_case"
                                  or "kebab_case": how a field label or
                                  constructor tag is spelled
  drop_prefix                     a prefix cut from each field label
  sum                             "tagged_object" (the default),
                                  "untagged", "object_with_single_field"
                                  or "two_elem_array"
  tag_field, contents_field       the keys of a tagged object ("tag",
                                  "contents")
  omit_nothing                    leave out `Option` fields that are `None`
  allow_omitted_fields            read a missing `Option` field as `None`
                                  (on by default)
  reject_unknown                  refuse an object with other keys
  unwrap_unary_records            encode a one-field record as its field
  tag_single_constructors         tag a type of one constructor too
  all_nullary_to_string_tag       encode a type whose constructors have
                                  no fields as the tag string (on by
                                  default)

A flag option is `name`, `name = true` or `name = false`. A record
field's `#[json(...)]` takes the one option `flatten`. Every use of the
attribute is checked where it is written, whether or not a deriving
clause reads it: one whose options do not read is refused with the
option named.

</details>

<details class="doc-synopsis" open><summary>Synopsis (6 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Casing">Casing</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Casing</strong></code></li><li><a class="syn-name" href="#t-Options">Options</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Options</strong></code></li><li><a class="syn-name" href="#t-SumMode">SumMode</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">SumMode</strong></code></li><li><a class="syn-name" href="#v-constructor-tag">constructor-tag</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">constructor-tag</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-field-label">field-label</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">field-label</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-options">options</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">options</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/reflect/#t-Attr" title="data/reflect.Attr">Attr</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <span class="tok-constructor">OptionError</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Casing">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Casing</strong></code><span class="doc-sig-links"><a href="#t-Casing" title="Permalink">#</a><a href="/packages/stdlib/meta/attr/json/source/#L62" title="View source at line 62">Source</a></span></div>
<div class="doc-body">

How a field label or constructor tag is spelled.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Identity"><code><strong class="tok-constructor">Identity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a></code></li><li id="k-SnakeCase"><code><strong class="tok-constructor">SnakeCase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a></code></li><li id="k-CamelCase"><code><strong class="tok-constructor">CamelCase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a></code></li><li id="k-KebabCase"><code><strong class="tok-constructor">KebabCase</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Options">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Options</strong></code><span class="doc-sig-links"><a href="#t-Options" title="Permalink">#</a><a href="/packages/stdlib/meta/attr/json/source/#L75" title="View source at line 75">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Options"><code><strong class="tok-constructor">Options</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-SumMode" title="meta/attr/json.SumMode">SumMode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">field_label</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a></code></li><li><code><span class="tok-variable">drop_prefix</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><code><span class="tok-variable">constructor_tag</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Casing" title="meta/attr/json.Casing">Casing</a></code></li><li><code><span class="tok-variable">sum</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-SumMode" title="meta/attr/json.SumMode">SumMode</a></code></li><li><code><span class="tok-variable">tag_field</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><code><span class="tok-variable">contents_field</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><code><span class="tok-variable">omit_nothing</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">allow_omitted_fields</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">reject_unknown</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">unwrap_unary_records</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">tag_single_constructors</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><code><span class="tok-variable">all_nullary_to_string_tag</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-SumMode">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">SumMode</strong></code><span class="doc-sig-links"><a href="#t-SumMode" title="Permalink">#</a><a href="/packages/stdlib/meta/attr/json/source/#L69" title="View source at line 69">Source</a></span></div>
<div class="doc-body">

How a value of a type with several constructors is encoded.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-TaggedObject"><code><strong class="tok-constructor">TaggedObject</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-SumMode" title="meta/attr/json.SumMode">SumMode</a></code></li><li id="k-Untagged"><code><strong class="tok-constructor">Untagged</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-SumMode" title="meta/attr/json.SumMode">SumMode</a></code></li><li id="k-ObjectWithSingleField"><code><strong class="tok-constructor">ObjectWithSingleField</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-SumMode" title="meta/attr/json.SumMode">SumMode</a></code></li><li id="k-TwoElemArray"><code><strong class="tok-constructor">TwoElemArray</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-SumMode" title="meta/attr/json.SumMode">SumMode</a></code></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-constructor-tag">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">constructor-tag</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-constructor-tag" title="Permalink">#</a><a href="/packages/stdlib/meta/attr/json/source/#L272" title="View source at line 272">Source</a></span></div>
<div class="doc-body">

A constructor tag: the constructor's name spelled as `constructor_tag`
says.

</div>
</article>

<article class="doc-entry" id="v-field-label">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">field-label</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-field-label" title="Permalink">#</a><a href="/packages/stdlib/meta/attr/json/source/#L261" title="View source at line 261">Source</a></span></div>
<div class="doc-body">

A field label: `drop_prefix` cut from the field's name, then spelled
as `field_label` says.

</div>
</article>

<article class="doc-entry" id="v-options">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">options</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/reflect/#t-Attr" title="data/reflect.Attr">Attr</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <span class="tok-constructor">OptionError</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/meta/attr/json/#t-Options" title="meta/attr/json.Options">Options</a></code><span class="doc-sig-links"><a href="#v-options" title="Permalink">#</a><a href="/packages/stdlib/meta/attr/json/source/#L105" title="View source at line 105">Source</a></span></div>
<div class="doc-body">

The options the `#[json(...)]` attributes among `attrs` set, read in
order over the defaults.

</div>
</article>
