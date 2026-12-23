# text/xml/binary

Base64Binary instances, using the prelude's Base64 codec.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/xml/binary</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/xml/binary/source/">View source</a><a href="/packages/search/?q=%2Btext/xml/binary">Search module</a><a href="/reference-sources/text/xml/binary.cinch" download="binary.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bytes](../../data/bytes.md), [data/result](../../data/result.md), [data/string](../../data/string.md), [text/base64/encoding](../base64/encoding.md), [text/scan](../scan.md), [text/xml/codec](codec.md), [text/xml/value](value.md).

<details class="doc-notes"><summary>Module notes</summary>

The xs:base64Binary instances, using the prelude's Base64 codec.

</details>

# Instances

Exported checked instances declared in this module. For law checking, see [rewrites and optimization](../../../reference/12-rewrites-and-optimization.md).

<ul class="doc-module-instances">
<li id="i-FromXml_Bytes"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/codec/#c-FromXml" title="text/xml/codec.FromXml">FromXml</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code> <span class="doc-inst-meta">Implicit · <code>text/xml/binary.FromXml_Bytes</code></span></li>
<li id="i-ToXml_Bytes"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/text/xml/codec/#c-ToXml" title="text/xml/codec.ToXml">ToXml</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code> <span class="doc-inst-meta">Implicit · <code>text/xml/binary.ToXml_Bytes</code></span></li>
</ul>
