# text/http

Pure HTTP/1.1 wire parsing/rendering, chunked transfer coding, status texts, canonical headers, forms and Go 1.22 ServeMux pattern routing.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import text/http</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/text/http/source/">View source</a><a href="/packages/search/?q=%2Btext/http">Search module</a><a href="/reference-sources/text/http.cinch" download="http.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../data/bool.md), [data/bytes](../data/bytes.md), [data/bytes/build](../data/bytes/build.md), [data/char](../data/char.md), [data/list](../data/list.md), [data/machine](../data/machine.md), [data/nat](../data/nat.md), [data/option](../data/option.md), [data/result](../data/result.md), [data/string](../data/string.md), [text/cookie](cookie.md), [text/show](show.md), [text/text-proto](text-proto.md), [text/url](url.md).

<details class="doc-notes"><summary>Module notes</summary>

Pure HTTP/1.1 protocol framing, status codes, canonical headers, request/response models and ServeMux routing.
Provides standard HTTP status codes and reason phrases, canonical MIME header operations built on
Text.TextProto, RFC 9112 HTTP/1.1 wire parsing and rendering with Content-Length and chunked transfer
encoding, query and URL-encoded form helpers built on Text.Url, cookie helpers built on Text.Cookie,
and a method/host/wildcard ServeMux router with specificity precedence, conflict detection, trailing-slash
redirects and 405 Allow generation.

</details>

<details class="doc-synopsis"><summary>Synopsis (187 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Header">Header</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Header</strong></code></li><li><a class="syn-name" href="#t-MuxMatch">MuxMatch</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">MuxMatch</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#t-MuxPattern">MuxPattern</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">MuxPattern</strong></code></li><li><a class="syn-name" href="#t-MuxSegment">MuxSegment</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">MuxSegment</strong></code></li><li><a class="syn-name" href="#t-PatternRelation">PatternRelation</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">PatternRelation</strong></code></li><li><a class="syn-name" href="#t-ProtoError">ProtoError</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ProtoError</strong></code></li><li><a class="syn-name" href="#t-ServeMux">ServeMux</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ServeMux</strong> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#t-Version">Version</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Version</strong></code></li><li><a class="syn-name" href="#t-WireRequest">WireRequest</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">WireRequest</strong></code></li><li><a class="syn-name" href="#t-WireResponse">WireResponse</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">WireResponse</strong></code></li><li><a class="syn-name" href="#v-canonical-header-key">canonical-header-key</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">canonical-header-key</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-chunk-decode">chunk-decode</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">chunk-decode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-chunk-encode">chunk-encode</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">chunk-encode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-clean-path">clean-path</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">clean-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-header-add">header-add</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-add</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-clone">header-clone</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-clone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-del">header-del</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-del</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-empty">header-empty</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-empty</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-entries">header-entries</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-entries</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code></li><li><a class="syn-name" href="#v-header-from-mime">header-from-mime</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-from-mime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/text-proto/#t-MimeHeader" title="text/text-proto.MimeHeader">MimeHeader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-from-pairs">header-from-pairs</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-from-pairs</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-get">header-get</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-get</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-header-keys">header-keys</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-keys</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-header-render">header-render</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-render</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-header-set">header-set</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-set</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-header-to-mime">header-to-mime</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-to-mime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/text-proto/#t-MimeHeader" title="text/text-proto.MimeHeader">MimeHeader</a></code></li><li><a class="syn-name" href="#v-header-to-pairs">header-to-pairs</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-to-pairs</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code></li><li><a class="syn-name" href="#v-header-values">header-values</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">header-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-http10">http10</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">http10</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code></li><li><a class="syn-name" href="#v-http11">http11</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">http11</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code></li><li><a class="syn-name" href="#v-method-connect">method-connect</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-connect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-delete">method-delete</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-delete</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-get">method-get</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-get</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-head">method-head</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-head</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-options">method-options</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-options</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-patch">method-patch</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-patch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-post">method-post</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-post</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-put">method-put</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-put</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-method-trace">method-trace</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">method-trace</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-mux-allow-header">mux-allow-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-allow-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-mux-empty">mux-empty</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-mux-handle">mux-handle</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-handle</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span>)</code></li><li><a class="syn-name" href="#v-mux-handler">mux-handler</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-handler</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-mux-match">mux-match</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-match</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-mux-parse-pattern">mux-parse-pattern</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-parse-pattern</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a></code></li><li><a class="syn-name" href="#v-mux-pattern-compare">mux-pattern-compare</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-pattern-compare</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code></li><li><a class="syn-name" href="#v-mux-pattern-host">mux-pattern-host</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-pattern-host</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-mux-pattern-method">mux-pattern-method</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-pattern-method</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-mux-pattern-string">mux-pattern-string</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">mux-pattern-string</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-new-request">new-request</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-parse-request">parse-request</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-parse-request-limit">parse-request-limit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-request-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-parse-response">parse-response</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-response</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-parse-response-for">parse-response-for</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-response-for</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-parse-response-limit">parse-response-limit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-response-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-parse-version">parse-version</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">parse-version</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code></li><li><a class="syn-name" href="#v-proto-error-message">proto-error-message</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">proto-error-message</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-render-request">render-request</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-render-request-chunked">render-request-chunked</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-request-chunked</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-render-response">render-response</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-response</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-render-response-chunked">render-response-chunked</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-response-chunked</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-render-response-for">render-response-for</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">render-response-for</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-req-add-cookie">req-add-cookie</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-add-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-add-header">req-add-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-add-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-body">req-body</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-req-close">req-close</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-close</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-req-content-length">req-content-length</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-content-length</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a></code></li><li><a class="syn-name" href="#v-req-cookie">req-cookie</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a></code></li><li><a class="syn-name" href="#v-req-cookies">req-cookies</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-cookies</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a></code></li><li><a class="syn-name" href="#v-req-form-value">req-form-value</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-form-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-header">req-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-header-values">req-header-values</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-header-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-headers">req-headers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-req-host">req-host</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-host</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-method">req-method</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-method</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-parse-form">req-parse-form</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-parse-form</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/error/#t-Failure" title="text/url/error.Failure">Failure</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/query/#t-Values" title="text/url/query.Values">Values</a></code></li><li><a class="syn-name" href="#v-req-path">req-path</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-path-value">req-path-value</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-path-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-path-values">req-path-values</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-path-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code></li><li><a class="syn-name" href="#v-req-post-form">req-post-form</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-post-form</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/error/#t-Failure" title="text/url/error.Failure">Failure</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/query/#t-Values" title="text/url/query.Values">Values</a></code></li><li><a class="syn-name" href="#v-req-proto">req-proto</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-proto</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-proto-major">req-proto-major</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-proto-major</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-req-proto-minor">req-proto-minor</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-proto-minor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-req-query">req-query</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-query</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/error/#t-Failure" title="text/url/error.Failure">Failure</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/query/#t-Values" title="text/url/query.Values">Values</a></code></li><li><a class="syn-name" href="#v-req-query-param">req-query-param</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-query-param</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-raw-path">req-raw-path</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-raw-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-raw-query">req-raw-query</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-raw-query</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-remote-addr">req-remote-addr</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-remote-addr</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-request-uri">req-request-uri</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-request-uri</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-req-trailers">req-trailers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-trailers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-req-with-body">req-with-body</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-with-header">req-with-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-with-headers">req-with-headers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-with-host">req-with-host</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-host</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-with-path-values">req-with-path-values</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-path-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-with-proto">req-with-proto</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-proto</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-req-with-remote-addr">req-with-remote-addr</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">req-with-remote-addr</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code></li><li><a class="syn-name" href="#v-resp-add-cookie">resp-add-cookie</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-add-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-add-header">resp-add-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-add-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-body">resp-body</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-resp-cookies">resp-cookies</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-cookies</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a></code></li><li><a class="syn-name" href="#v-resp-header">resp-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-resp-header-values">resp-header-values</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-header-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-resp-headers">resp-headers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-resp-proto-major">resp-proto-major</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-proto-major</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-resp-proto-minor">resp-proto-minor</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-proto-minor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-resp-reason">resp-reason</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-reason</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-resp-status">resp-status</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-status</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-resp-trailers">resp-trailers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-trailers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-resp-with-body">resp-with-body</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-with-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-with-header">resp-with-header</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-with-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-with-headers">resp-with-headers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-with-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-with-reason">resp-with-reason</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-with-reason</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-with-status">resp-with-status</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-with-status</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-resp-with-trailers">resp-with-trailers</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">resp-with-trailers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-response-bytes">response-bytes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">response-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-response-error">response-error</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">response-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-response-new">response-new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">response-new</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-response-redirect">response-redirect</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">response-redirect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-response-text">response-text</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">response-text</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code></li><li><a class="syn-name" href="#v-set-cookie">set-cookie</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">set-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code></li><li><a class="syn-name" href="#v-status-accepted">status-accepted</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-accepted</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-already-reported">status-already-reported</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-already-reported</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-bad-gateway">status-bad-gateway</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-bad-gateway</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-bad-request">status-bad-request</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-bad-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-conflict">status-conflict</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-conflict</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-continue">status-continue</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-continue</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-created">status-created</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-created</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-early-hints">status-early-hints</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-early-hints</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-expectation-failed">status-expectation-failed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-expectation-failed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-failed-dependency">status-failed-dependency</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-failed-dependency</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-forbidden">status-forbidden</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-forbidden</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-found">status-found</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-found</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-gateway-timeout">status-gateway-timeout</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-gateway-timeout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-gone">status-gone</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-gone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-im-used">status-im-used</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-im-used</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-insufficient-storage">status-insufficient-storage</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-insufficient-storage</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-internal-server-error">status-internal-server-error</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-internal-server-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-length-required">status-length-required</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-length-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-locked">status-locked</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-locked</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-loop-detected">status-loop-detected</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-loop-detected</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-method-not-allowed">status-method-not-allowed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-method-not-allowed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-misdirected-request">status-misdirected-request</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-misdirected-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-moved-permanently">status-moved-permanently</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-moved-permanently</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-multi-status">status-multi-status</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-multi-status</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-multiple-choices">status-multiple-choices</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-multiple-choices</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-network-authentication-required">status-network-authentication-required</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-network-authentication-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-no-content">status-no-content</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-no-content</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-non-authoritative-info">status-non-authoritative-info</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-non-authoritative-info</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-not-acceptable">status-not-acceptable</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-not-acceptable</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-not-extended">status-not-extended</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-not-extended</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-not-found">status-not-found</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-not-found</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-not-implemented">status-not-implemented</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-not-implemented</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-not-modified">status-not-modified</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-not-modified</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-ok">status-ok</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-ok</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-partial-content">status-partial-content</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-partial-content</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-payment-required">status-payment-required</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-payment-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-permanent-redirect">status-permanent-redirect</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-permanent-redirect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-precondition-failed">status-precondition-failed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-precondition-failed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-precondition-required">status-precondition-required</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-precondition-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-processing">status-processing</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-processing</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-proxy-auth-required">status-proxy-auth-required</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-proxy-auth-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-request-entity-too-large">status-request-entity-too-large</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-request-entity-too-large</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-request-header-fields-too-large">status-request-header-fields-too-large</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-request-header-fields-too-large</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-request-timeout">status-request-timeout</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-request-timeout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-request-uri-too-long">status-request-uri-too-long</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-request-uri-too-long</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-requested-range-not-satisfiable">status-requested-range-not-satisfiable</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-requested-range-not-satisfiable</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-reset-content">status-reset-content</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-reset-content</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-see-other">status-see-other</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-see-other</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-service-unavailable">status-service-unavailable</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-service-unavailable</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-switching-protocols">status-switching-protocols</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-switching-protocols</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-teapot">status-teapot</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-teapot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-temporary-redirect">status-temporary-redirect</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-temporary-redirect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-text">status-text</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-text</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-status-too-early">status-too-early</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-too-early</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-too-many-requests">status-too-many-requests</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-too-many-requests</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-unauthorized">status-unauthorized</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-unauthorized</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-unavailable-for-legal-reasons">status-unavailable-for-legal-reasons</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-unavailable-for-legal-reasons</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-unprocessable-entity">status-unprocessable-entity</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-unprocessable-entity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-unsupported-media-type">status-unsupported-media-type</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-unsupported-media-type</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-upgrade-required">status-upgrade-required</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-upgrade-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-use-proxy">status-use-proxy</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-use-proxy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-variant-also-negotiates">status-variant-also-negotiates</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-variant-also-negotiates</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-status-version-not-supported">status-version-not-supported</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">status-version-not-supported</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-version-major">version-major</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">version-major</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-version-minor">version-minor</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">version-minor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-version-string">version-string</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">version-string</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Header">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Header</strong></code><span class="doc-sig-links"><a href="#t-Header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L681" title="View source at line 681">Source</a></span></div>
<div class="doc-body">

Canonical HTTP header multimap backed by Text.TextProto.MimeHeader.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Map"><code><strong class="tok-constructor">Map</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/text-proto/#t-MimeHeader" title="text/text-proto.MimeHeader">MimeHeader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><div class="doc-child-prose">Wrap an underlying canonical MIME header map.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-MuxMatch">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">MuxMatch</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-MuxMatch" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L2003" title="View source at line 2003">Source</a></span></div>
<div class="doc-body">

The outcome of matching an HTTP request against a ServeMux.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-MuxMatched"><code><strong class="tok-constructor">MuxMatched</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code><div class="doc-child-prose">Matched a registered route: handler, pattern string, and extracted path parameter pairs.</div></li><li id="k-MuxRedirect"><code><strong class="tok-constructor">MuxRedirect</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code><div class="doc-child-prose">Canonical path or trailing-slash redirect: Location header value and status code (301 or 307).</div></li><li id="k-MuxMethodNotAllowed"><code><strong class="tok-constructor">MuxMethodNotAllowed</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code><div class="doc-child-prose">Path and host matched one or more routes for other methods: sorted allowed methods.</div></li><li id="k-MuxNotFound"><code><strong class="tok-constructor">MuxNotFound</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code><div class="doc-child-prose">No route matched the request.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-MuxPattern">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">MuxPattern</strong></code><span class="doc-sig-links"><a href="#t-MuxPattern" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1703" title="View source at line 1703">Source</a></span></div>
<div class="doc-body">

A parsed ServeMux route pattern with original text, optional method, optional host and segments.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-MuxPattern"><code><strong class="tok-constructor">MuxPattern</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxSegment" title="text/http.MuxSegment">MuxSegment</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a></code><div class="doc-child-prose">Pattern fields: original string, method, host, segments.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-MuxSegment">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">MuxSegment</strong></code><span class="doc-sig-links"><a href="#t-MuxSegment" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1692" title="View source at line 1692">Source</a></span></div>
<div class="doc-body">

One parsed segment in a ServeMux route pattern.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Literal"><code><strong class="tok-constructor">Literal</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxSegment" title="text/http.MuxSegment">MuxSegment</a></code><div class="doc-child-prose">An unescaped literal path segment.</div></li><li id="k-Wild"><code><strong class="tok-constructor">Wild</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxSegment" title="text/http.MuxSegment">MuxSegment</a></code><div class="doc-child-prose">A single-segment wildcard &quot;{name}&quot;.</div></li><li id="k-Multi"><code><strong class="tok-constructor">Multi</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxSegment" title="text/http.MuxSegment">MuxSegment</a></code><div class="doc-child-prose">A multi-segment wildcard &quot;{name...}&quot; or trailing slash (empty name).</div></li><li id="k-ExactEnd"><code><strong class="tok-constructor">ExactEnd</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxSegment" title="text/http.MuxSegment">MuxSegment</a></code><div class="doc-child-prose">The exact-end anchor &quot;{$}&quot;.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-PatternRelation">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">PatternRelation</strong></code><span class="doc-sig-links"><a href="#t-PatternRelation" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1851" title="View source at line 1851">Source</a></span></div>
<div class="doc-body">

Specificity relationship between two route patterns.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Disjoint"><code><strong class="tok-constructor">Disjoint</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code><div class="doc-child-prose">No request matches both patterns.</div></li><li id="k-Equivalent"><code><strong class="tok-constructor">Equivalent</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code><div class="doc-child-prose">Both patterns match the exact same set of requests.</div></li><li id="k-MoreSpecific"><code><strong class="tok-constructor">MoreSpecific</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code><div class="doc-child-prose">The first pattern matches a strict subset of the second pattern's requests.</div></li><li id="k-LessSpecific"><code><strong class="tok-constructor">LessSpecific</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code><div class="doc-child-prose">The second pattern matches a strict subset of the first pattern's requests.</div></li><li id="k-Overlaps"><code><strong class="tok-constructor">Overlaps</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code><div class="doc-child-prose">Both patterns match some common requests, but neither is more specific.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-ProtoError">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ProtoError</strong></code><span class="doc-sig-links"><a href="#t-ProtoError" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L442" title="View source at line 442">Source</a></span></div>
<div class="doc-body">

A named HTTP/1.1 framing, parsing or route pattern error.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-ProtoIncomplete"><code><strong class="tok-constructor">ProtoIncomplete</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">More input bytes are required before a complete message can be parsed.</div></li><li id="k-ProtoBadRequestLine"><code><strong class="tok-constructor">ProtoBadRequestLine</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">The request line is syntactically invalid.</div></li><li id="k-ProtoBadStatusLine"><code><strong class="tok-constructor">ProtoBadStatusLine</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">The status line is syntactically invalid.</div></li><li id="k-ProtoBadHeader"><code><strong class="tok-constructor">ProtoBadHeader</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A header block or header line is malformed.</div></li><li id="k-ProtoInvalidVersion"><code><strong class="tok-constructor">ProtoInvalidVersion</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">The HTTP version token is unsupported or malformed.</div></li><li id="k-ProtoInvalidContentLength"><code><strong class="tok-constructor">ProtoInvalidContentLength</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A Content-Length header value is not a valid non-negative decimal integer.</div></li><li id="k-ProtoConflictingContentLength"><code><strong class="tok-constructor">ProtoConflictingContentLength</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">Multiple Content-Length headers carried differing values.</div></li><li id="k-ProtoUnsupportedTransferEncoding"><code><strong class="tok-constructor">ProtoUnsupportedTransferEncoding</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A Transfer-Encoding value other than chunked was supplied.</div></li><li id="k-ProtoBadChunk"><code><strong class="tok-constructor">ProtoBadChunk</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A chunked transfer-encoding frame is malformed.</div></li><li id="k-ProtoTruncatedBody"><code><strong class="tok-constructor">ProtoTruncatedBody</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A framed body ended before the declared length or final zero chunk.</div></li><li id="k-ProtoTooLarge"><code><strong class="tok-constructor">ProtoTooLarge</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A header section or message body exceeded the configured byte limit.</div></li><li id="k-ProtoBadPattern"><code><strong class="tok-constructor">ProtoBadPattern</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A ServeMux route pattern failed syntax validation.</div></li><li id="k-ProtoPatternConflict"><code><strong class="tok-constructor">ProtoPatternConflict</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a></code><div class="doc-child-prose">A ServeMux route pattern conflicts with an already-registered pattern.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-ServeMux">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">ServeMux</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#t-ServeMux" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1975" title="View source at line 1975">Source</a></span></div>
<div class="doc-body">

An immutable HTTP request multiplexer parameterized by its handler type.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-ServeMux"><code><strong class="tok-constructor">ServeMux</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<span class="tok-constructor">MuxEntry</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span></code><div class="doc-child-prose">Registered entries.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Version">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Version</strong></code><span class="doc-sig-links"><a href="#t-Version" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L800" title="View source at line 800">Source</a></span></div>
<div class="doc-body">

An HTTP protocol version consisting of major and minor numbers.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Version"><code><strong class="tok-constructor">Version</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code><div class="doc-child-prose">Major and minor version numbers.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-WireRequest">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">WireRequest</strong></code><span class="doc-sig-links"><a href="#t-WireRequest" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L850" title="View source at line 850">Source</a></span></div>
<div class="doc-body">

An immutable HTTP/1.1 request: method, raw request-target URI, host, decoded path, raw path,
raw query, protocol major/minor, headers, body, trailers, matched path values, remote address,
declared content length (-1 when chunked/unknown), and close flag.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-WireRequest"><code><strong class="tok-constructor">WireRequest</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><div class="doc-child-prose">Request fields in the order listed above.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-WireResponse">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">WireResponse</strong></code><span class="doc-sig-links"><a href="#t-WireResponse" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1138" title="View source at line 1138">Source</a></span></div>
<div class="doc-body">

An immutable HTTP/1.1 response: status code, reason phrase, major/minor version, headers, body and trailers.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-WireResponse"><code><strong class="tok-constructor">WireResponse</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><div class="doc-child-prose">Response fields in the order listed above.</div></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-canonical-header-key">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">canonical-header-key</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-canonical-header-key" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L686" title="View source at line 686">Source</a></span></div>
<div class="doc-body">

Canonicalize an HTTP header field name using Text.TextProto.

</div>
</article>

<article class="doc-entry" id="v-chunk-decode">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">chunk-decode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-chunk-decode" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1290" title="View source at line 1290">Source</a></span></div>
<div class="doc-body">

Decode an HTTP/1.1 chunked body and optional trailing headers starting at offset start.
Returns decoded body bytes, trailers, and the next byte offset after the terminating blank line.

</div>
</article>

<article class="doc-entry" id="v-chunk-encode">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">chunk-encode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-chunk-encode" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1268" title="View source at line 1268">Source</a></span></div>
<div class="doc-body">

Encode raw body bytes using HTTP/1.1 chunked transfer encoding with a given maximum chunk size.

</div>
</article>

<article class="doc-entry" id="v-clean-path">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">clean-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-clean-path" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1649" title="View source at line 1649">Source</a></span></div>
<div class="doc-body">

Return the canonical URL path for p, eliminating "." and ".." elements and repeated slashes,
preserving a trailing slash when present.

</div>
</article>

<article class="doc-entry" id="v-header-add">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-add</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-add" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L694" title="View source at line 694">Source</a></span></div>
<div class="doc-body">

Append a value for a header field, canonicalizing the field name.

</div>
</article>

<article class="doc-entry" id="v-header-clone">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-clone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-clone" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L744" title="View source at line 744">Source</a></span></div>
<div class="doc-body">

Return an independent copy of a header map.

</div>
</article>

<article class="doc-entry" id="v-header-del">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-del</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-del" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L722" title="View source at line 722">Source</a></span></div>
<div class="doc-body">

Delete a header field and all its values.

</div>
</article>

<article class="doc-entry" id="v-header-empty">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-empty</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-empty" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L690" title="View source at line 690">Source</a></span></div>
<div class="doc-body">

An empty HTTP header map.

</div>
</article>

<article class="doc-entry" id="v-header-entries">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-entries</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code><span class="doc-sig-links"><a href="#v-header-entries" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L732" title="View source at line 732">Source</a></span></div>
<div class="doc-body">

All header fields with their ordered value lists.

</div>
</article>

<article class="doc-entry" id="v-header-from-mime">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-from-mime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/text-proto/#t-MimeHeader" title="text/text-proto.MimeHeader">MimeHeader</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-from-mime" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L786" title="View source at line 786">Source</a></span></div>
<div class="doc-body">

Wrap a Text.TextProto.MimeHeader as an HttpHeader.

</div>
</article>

<article class="doc-entry" id="v-header-from-pairs">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-from-pairs</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-from-pairs" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L748" title="View source at line 748">Source</a></span></div>
<div class="doc-body">

Construct a header map from name/value pairs in order.

</div>
</article>

<article class="doc-entry" id="v-header-get">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-get</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-header-get" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L704" title="View source at line 704">Source</a></span></div>
<div class="doc-body">

Retrieve the first value for a header field, if present.

</div>
</article>

<article class="doc-entry" id="v-header-keys">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-keys</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-header-keys" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L727" title="View source at line 727">Source</a></span></div>
<div class="doc-body">

All canonical header keys in insertion order.

</div>
</article>

<article class="doc-entry" id="v-header-render">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-render</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-header-render" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L776" title="View source at line 776">Source</a></span></div>
<div class="doc-body">

Render HTTP headers as wire lines followed by the terminating CRLF blank line.

</div>
</article>

<article class="doc-entry" id="v-header-set">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-set</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-header-set" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L699" title="View source at line 699">Source</a></span></div>
<div class="doc-body">

Replace all values for a header field with a single value.

</div>
</article>

<article class="doc-entry" id="v-header-to-mime">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-to-mime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/text-proto/#t-MimeHeader" title="text/text-proto.MimeHeader">MimeHeader</a></code><span class="doc-sig-links"><a href="#v-header-to-mime" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L781" title="View source at line 781">Source</a></span></div>
<div class="doc-body">

Unwrap the underlying Text.TextProto.MimeHeader.

</div>
</article>

<article class="doc-entry" id="v-header-to-pairs">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-to-pairs</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code><span class="doc-sig-links"><a href="#v-header-to-pairs" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L759" title="View source at line 759">Source</a></span></div>
<div class="doc-body">

Flatten a header map into ordered (CanonicalKey, Value) pairs.

</div>
</article>

<article class="doc-entry" id="v-header-values">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">header-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-header-values" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L711" title="View source at line 711">Source</a></span></div>
<div class="doc-body">

Retrieve all values for a header field in insertion order.

</div>
</article>

<article class="doc-entry" id="v-http10">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">http10</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code><span class="doc-sig-links"><a href="#v-http10" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L805" title="View source at line 805">Source</a></span></div>
<div class="doc-body">

HTTP/1.0 protocol version.

</div>
</article>

<article class="doc-entry" id="v-http11">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">http11</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code><span class="doc-sig-links"><a href="#v-http11" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L809" title="View source at line 809">Source</a></span></div>
<div class="doc-body">

HTTP/1.1 protocol version.

</div>
</article>

<article class="doc-entry" id="v-method-connect">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-connect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-connect" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L426" title="View source at line 426">Source</a></span></div>
<div class="doc-body">

The HTTP CONNECT method token.

</div>
</article>

<article class="doc-entry" id="v-method-delete">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-delete</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-delete" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L422" title="View source at line 422">Source</a></span></div>
<div class="doc-body">

The HTTP DELETE method token.

</div>
</article>

<article class="doc-entry" id="v-method-get">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-get</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-get" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L402" title="View source at line 402">Source</a></span></div>
<div class="doc-body">

The HTTP GET method token.

</div>
</article>

<article class="doc-entry" id="v-method-head">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-head</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-head" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L406" title="View source at line 406">Source</a></span></div>
<div class="doc-body">

The HTTP HEAD method token.

</div>
</article>

<article class="doc-entry" id="v-method-options">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-options</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-options" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L430" title="View source at line 430">Source</a></span></div>
<div class="doc-body">

The HTTP OPTIONS method token.

</div>
</article>

<article class="doc-entry" id="v-method-patch">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-patch</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-patch" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L418" title="View source at line 418">Source</a></span></div>
<div class="doc-body">

The HTTP PATCH method token.

</div>
</article>

<article class="doc-entry" id="v-method-post">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-post</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-post" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L410" title="View source at line 410">Source</a></span></div>
<div class="doc-body">

The HTTP POST method token.

</div>
</article>

<article class="doc-entry" id="v-method-put">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-put</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-put" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L414" title="View source at line 414">Source</a></span></div>
<div class="doc-body">

The HTTP PUT method token.

</div>
</article>

<article class="doc-entry" id="v-method-trace">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">method-trace</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-method-trace" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L434" title="View source at line 434">Source</a></span></div>
<div class="doc-body">

The HTTP TRACE method token.

</div>
</article>

<article class="doc-entry" id="v-mux-allow-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-allow-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-mux-allow-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L2168" title="View source at line 2168">Source</a></span></div>
<div class="doc-body">

Format a list of allowed methods as a standard HTTP Allow header value.

</div>
</article>

<article class="doc-entry" id="v-mux-empty">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-empty</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-mux-empty" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1980" title="View source at line 1980">Source</a></span></div>
<div class="doc-body">

An empty ServeMux with no registered routes.

</div>
</article>

<article class="doc-entry" id="v-mux-handle">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-handle</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span>)</code><span class="doc-sig-links"><a href="#v-mux-handle" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1984" title="View source at line 1984">Source</a></span></div>
<div class="doc-body">

Register a pattern and handler, rejecting invalid syntax or conflicting routes.

</div>
</article>

<article class="doc-entry" id="v-mux-handler">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-handler</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-mux-handler" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L2014" title="View source at line 2014">Source</a></span></div>
<div class="doc-body">

Match an HTTP wire request against a ServeMux.

</div>
</article>

<article class="doc-entry" id="v-mux-match">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-match</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ServeMux" title="text/http.ServeMux">ServeMux</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxMatch" title="text/http.MuxMatch">MuxMatch</a> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-mux-match" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L2019" title="View source at line 2019">Source</a></span></div>
<div class="doc-body">

Match a method, host and path (optionally containing "?query") against a ServeMux.

</div>
</article>

<article class="doc-entry" id="v-mux-parse-pattern">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-parse-pattern</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a></code><span class="doc-sig-links"><a href="#v-mux-parse-pattern" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1724" title="View source at line 1724">Source</a></span></div>
<div class="doc-body">

Parse and validate a route pattern of the form "[METHOD ][HOST]/[PATH]".

</div>
</article>

<article class="doc-entry" id="v-mux-pattern-compare">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-pattern-compare</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-PatternRelation" title="text/http.PatternRelation">PatternRelation</a></code><span class="doc-sig-links"><a href="#v-mux-pattern-compare" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1892" title="View source at line 1892">Source</a></span></div>
<div class="doc-body">

Compare two route patterns for precedence and conflicts.
When patterns would otherwise overlap or invert on path/method, a pattern with an explicit host
takes precedence over a host-less pattern.

</div>
</article>

<article class="doc-entry" id="v-mux-pattern-host">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-pattern-host</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-mux-pattern-host" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1716" title="View source at line 1716">Source</a></span></div>
<div class="doc-body">

Host constraint of a parsed route pattern (empty if unconstrained).

</div>
</article>

<article class="doc-entry" id="v-mux-pattern-method">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-pattern-method</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-mux-pattern-method" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1712" title="View source at line 1712">Source</a></span></div>
<div class="doc-body">

Method constraint of a parsed route pattern (empty if unconstrained).

</div>
</article>

<article class="doc-entry" id="v-mux-pattern-string">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">mux-pattern-string</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-MuxPattern" title="text/http.MuxPattern">MuxPattern</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-mux-pattern-string" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1708" title="View source at line 1708">Source</a></span></div>
<div class="doc-body">

Original text of a parsed route pattern.

</div>
</article>

<article class="doc-entry" id="v-new-request">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-new-request" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L855" title="View source at line 855">Source</a></span></div>
<div class="doc-body">

Construct a fresh HTTP/1.1 request from method, target URI/path, and body bytes.

</div>
</article>

<article class="doc-entry" id="v-parse-request">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-parse-request" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1424" title="View source at line 1424">Source</a></span></div>
<div class="doc-body">

Parse one HTTP/1.1 request from wire bytes, returning the request and exact bytes consumed.

</div>
</article>

<article class="doc-entry" id="v-parse-request-limit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-request-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-parse-request-limit" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1428" title="View source at line 1428">Source</a></span></div>
<div class="doc-body">

Parse one HTTP/1.1 request with explicit header and body byte limits (0 disables a limit).

</div>
</article>

<article class="doc-entry" id="v-parse-response">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-response</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-parse-response" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1526" title="View source at line 1526">Source</a></span></div>
<div class="doc-body">

Parse an HTTP/1.1 response assuming a GET request.

</div>
</article>

<article class="doc-entry" id="v-parse-response-for">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-response-for</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-parse-response-for" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1530" title="View source at line 1530">Source</a></span></div>
<div class="doc-body">

Parse an HTTP/1.1 response for a given request method (handling HEAD and bodyless statuses).

</div>
</article>

<article class="doc-entry" id="v-parse-response-limit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-response-limit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-parse-response-limit" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1534" title="View source at line 1534">Source</a></span></div>
<div class="doc-body">

Parse an HTTP/1.1 response with explicit request method, header limit, and body limit.

</div>
</article>

<article class="doc-entry" id="v-parse-version">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">parse-version</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a></code><span class="doc-sig-links"><a href="#v-parse-version" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L826" title="View source at line 826">Source</a></span></div>
<div class="doc-body">

Parse an HTTP version token "HTTP/&lt;major>.&lt;minor>".

</div>
</article>

<article class="doc-entry" id="v-proto-error-message">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">proto-error-message</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-ProtoError" title="text/http.ProtoError">ProtoError</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-proto-error-message" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L471" title="View source at line 471">Source</a></span></div>
<div class="doc-body">

Render a readable diagnostic for an HTTP protocol error.

</div>
</article>

<article class="doc-entry" id="v-render-request">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-render-request" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1494" title="View source at line 1494">Source</a></span></div>
<div class="doc-body">

Render an HTTP/1.1 request to wire bytes using Content-Length when a body is present.

</div>
</article>

<article class="doc-entry" id="v-render-request-chunked">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-request-chunked</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-render-request-chunked" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1508" title="View source at line 1508">Source</a></span></div>
<div class="doc-body">

Render an HTTP/1.1 request using Transfer-Encoding: chunked with the specified chunk size.

</div>
</article>

<article class="doc-entry" id="v-render-response">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-response</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-render-response" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1605" title="View source at line 1605">Source</a></span></div>
<div class="doc-body">

Render an HTTP/1.1 response to wire bytes with automatic status text and Content-Length.

</div>
</article>

<article class="doc-entry" id="v-render-response-chunked">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-response-chunked</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-render-response-chunked" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1630" title="View source at line 1630">Source</a></span></div>
<div class="doc-body">

Render an HTTP/1.1 response using Transfer-Encoding: chunked.

</div>
</article>

<article class="doc-entry" id="v-render-response-for">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">render-response-for</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-render-response-for" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1609" title="View source at line 1609">Source</a></span></div>
<div class="doc-body">

Render an HTTP/1.1 response for a specific request method (omitting wire body for HEAD).

</div>
</article>

<article class="doc-entry" id="v-req-add-cookie">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-add-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-add-cookie" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1039" title="View source at line 1039">Source</a></span></div>
<div class="doc-body">

Append a cookie name=value pair to the request's Cookie header.

</div>
</article>

<article class="doc-entry" id="v-req-add-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-add-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-add-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L997" title="View source at line 997">Source</a></span></div>
<div class="doc-body">

Return a request with an additional header value appended.

</div>
</article>

<article class="doc-entry" id="v-req-body">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-req-body" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L956" title="View source at line 956">Source</a></span></div>
<div class="doc-body">

The decoded body bytes of a request.

</div>
</article>

<article class="doc-entry" id="v-req-close">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-close</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-req-close" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L987" title="View source at line 987">Source</a></span></div>
<div class="doc-body">

Whether the connection should be closed after replying to this request.

</div>
</article>

<article class="doc-entry" id="v-req-content-length">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-content-length</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a></code><span class="doc-sig-links"><a href="#v-req-content-length" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L983" title="View source at line 983">Source</a></span></div>
<div class="doc-body">

The declared content length (-1 when chunked or unspecified).

</div>
</article>

<article class="doc-entry" id="v-req-cookie">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a></code><span class="doc-sig-links"><a href="#v-req-cookie" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1063" title="View source at line 1063">Source</a></span></div>
<div class="doc-body">

Find the first request cookie matching name.

</div>
</article>

<article class="doc-entry" id="v-req-cookies">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-cookies</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a></code><span class="doc-sig-links"><a href="#v-req-cookies" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1047" title="View source at line 1047">Source</a></span></div>
<div class="doc-body">

Parse all cookies carried in the request's Cookie headers via Text.Cookie.

</div>
</article>

<article class="doc-entry" id="v-req-form-value">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-form-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-form-value" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1125" title="View source at line 1125">Source</a></span></div>
<div class="doc-body">

Look up the first form value (body parameters before query parameters).

</div>
</article>

<article class="doc-entry" id="v-req-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L948" title="View source at line 948">Source</a></span></div>
<div class="doc-body">

Retrieve the first value for a request header.

</div>
</article>

<article class="doc-entry" id="v-req-header-values">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-header-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-header-values" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L952" title="View source at line 952">Source</a></span></div>
<div class="doc-body">

Retrieve all values for a request header.

</div>
</article>

<article class="doc-entry" id="v-req-headers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-req-headers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L944" title="View source at line 944">Source</a></span></div>
<div class="doc-body">

The canonical header map of a request.

</div>
</article>

<article class="doc-entry" id="v-req-host">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-host</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-host" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L916" title="View source at line 916">Source</a></span></div>
<div class="doc-body">

The host of a request.

</div>
</article>

<article class="doc-entry" id="v-req-method">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-method</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-method" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L908" title="View source at line 908">Source</a></span></div>
<div class="doc-body">

The HTTP method of a request.

</div>
</article>

<article class="doc-entry" id="v-req-parse-form">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-parse-form</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/error/#t-Failure" title="text/url/error.Failure">Failure</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/query/#t-Values" title="text/url/query.Values">Values</a></code><span class="doc-sig-links"><a href="#v-req-parse-form" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1104" title="View source at line 1104">Source</a></span></div>
<div class="doc-body">

Parse both URL-encoded body parameters (taking priority) and URL query parameters.

</div>
</article>

<article class="doc-entry" id="v-req-path">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-path" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L920" title="View source at line 920">Source</a></span></div>
<div class="doc-body">

The decoded path of a request.

</div>
</article>

<article class="doc-entry" id="v-req-path-value">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-path-value</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-path-value" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L968" title="View source at line 968">Source</a></span></div>
<div class="doc-body">

Look up a single matched route path parameter by name.

</div>
</article>

<article class="doc-entry" id="v-req-path-values">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-path-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>)</code><span class="doc-sig-links"><a href="#v-req-path-values" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L964" title="View source at line 964">Source</a></span></div>
<div class="doc-body">

All matched route path parameter bindings.

</div>
</article>

<article class="doc-entry" id="v-req-post-form">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-post-form</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/error/#t-Failure" title="text/url/error.Failure">Failure</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/query/#t-Values" title="text/url/query.Values">Values</a></code><span class="doc-sig-links"><a href="#v-req-post-form" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1088" title="View source at line 1088">Source</a></span></div>
<div class="doc-body">

Parse application/x-www-form-urlencoded parameters from a POST, PUT or PATCH request body.

</div>
</article>

<article class="doc-entry" id="v-req-proto">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-proto</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-proto" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L940" title="View source at line 940">Source</a></span></div>
<div class="doc-body">

The HTTP protocol version string (such as "HTTP/1.1") of a request.

</div>
</article>

<article class="doc-entry" id="v-req-proto-major">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-proto-major</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-req-proto-major" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L932" title="View source at line 932">Source</a></span></div>
<div class="doc-body">

The HTTP major version number of a request.

</div>
</article>

<article class="doc-entry" id="v-req-proto-minor">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-proto-minor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-req-proto-minor" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L936" title="View source at line 936">Source</a></span></div>
<div class="doc-body">

The HTTP minor version number of a request.

</div>
</article>

<article class="doc-entry" id="v-req-query">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-query</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/error/#t-Failure" title="text/url/error.Failure">Failure</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/url/query/#t-Values" title="text/url/query.Values">Values</a></code><span class="doc-sig-links"><a href="#v-req-query" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1073" title="View source at line 1073">Source</a></span></div>
<div class="doc-body">

Parse the request's raw query string into URL values via Text.Url.

</div>
</article>

<article class="doc-entry" id="v-req-query-param">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-query-param</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-query-param" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1079" title="View source at line 1079">Source</a></span></div>
<div class="doc-body">

Look up the first value of a query parameter by name.

</div>
</article>

<article class="doc-entry" id="v-req-raw-path">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-raw-path</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-raw-path" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L924" title="View source at line 924">Source</a></span></div>
<div class="doc-body">

The raw escaped path of a request.

</div>
</article>

<article class="doc-entry" id="v-req-raw-query">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-raw-query</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-raw-query" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L928" title="View source at line 928">Source</a></span></div>
<div class="doc-body">

The raw query string (without leading '?') of a request.

</div>
</article>

<article class="doc-entry" id="v-req-remote-addr">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-remote-addr</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-remote-addr" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L979" title="View source at line 979">Source</a></span></div>
<div class="doc-body">

The remote address string recorded on a request.

</div>
</article>

<article class="doc-entry" id="v-req-request-uri">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-request-uri</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-req-request-uri" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L912" title="View source at line 912">Source</a></span></div>
<div class="doc-body">

The raw request-target URI of a request.

</div>
</article>

<article class="doc-entry" id="v-req-trailers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-trailers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-req-trailers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L960" title="View source at line 960">Source</a></span></div>
<div class="doc-body">

The trailing headers decoded after a chunked request body.

</div>
</article>

<article class="doc-entry" id="v-req-with-body">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-body" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1015" title="View source at line 1015">Source</a></span></div>
<div class="doc-body">

Return a request with its body bytes replaced and content length updated.

</div>
</article>

<article class="doc-entry" id="v-req-with-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L991" title="View source at line 991">Source</a></span></div>
<div class="doc-body">

Return a request with a header replaced.

</div>
</article>

<article class="doc-entry" id="v-req-with-headers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-headers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1003" title="View source at line 1003">Source</a></span></div>
<div class="doc-body">

Return a request with its entire header map replaced.

</div>
</article>

<article class="doc-entry" id="v-req-with-host">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-host</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-host" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1009" title="View source at line 1009">Source</a></span></div>
<div class="doc-body">

Return a request with its Host field updated.

</div>
</article>

<article class="doc-entry" id="v-req-with-path-values">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-path-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-path-values" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1021" title="View source at line 1021">Source</a></span></div>
<div class="doc-body">

Return a request with matched route path parameters attached.

</div>
</article>

<article class="doc-entry" id="v-req-with-proto">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-proto</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-proto" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1033" title="View source at line 1033">Source</a></span></div>
<div class="doc-body">

Return a request with its protocol version updated.

</div>
</article>

<article class="doc-entry" id="v-req-with-remote-addr">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">req-with-remote-addr</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireRequest" title="text/http.WireRequest">WireRequest</a></code><span class="doc-sig-links"><a href="#v-req-with-remote-addr" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1027" title="View source at line 1027">Source</a></span></div>
<div class="doc-body">

Return a request with its remote address updated.

</div>
</article>

<article class="doc-entry" id="v-resp-add-cookie">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-add-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-add-cookie" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1259" title="View source at line 1259">Source</a></span></div>
<div class="doc-body">

Append a Set-Cookie header to a response.

</div>
</article>

<article class="doc-entry" id="v-resp-add-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-add-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-add-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1239" title="View source at line 1239">Source</a></span></div>
<div class="doc-body">

Return a response with an additional header value appended.

</div>
</article>

<article class="doc-entry" id="v-resp-body">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-resp-body" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1204" title="View source at line 1204">Source</a></span></div>
<div class="doc-body">

The decoded body bytes of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-cookies">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-cookies</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a></code><span class="doc-sig-links"><a href="#v-resp-cookies" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1212" title="View source at line 1212">Source</a></span></div>
<div class="doc-body">

Parse all valid Set-Cookie headers from a response via Text.Cookie.

</div>
</article>

<article class="doc-entry" id="v-resp-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-resp-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1196" title="View source at line 1196">Source</a></span></div>
<div class="doc-body">

Look up the first value of a response header.

</div>
</article>

<article class="doc-entry" id="v-resp-header-values">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-header-values</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-resp-header-values" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1200" title="View source at line 1200">Source</a></span></div>
<div class="doc-body">

Look up all values of a response header.

</div>
</article>

<article class="doc-entry" id="v-resp-headers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-resp-headers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1192" title="View source at line 1192">Source</a></span></div>
<div class="doc-body">

The canonical header map of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-proto-major">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-proto-major</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-resp-proto-major" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1184" title="View source at line 1184">Source</a></span></div>
<div class="doc-body">

The HTTP major version of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-proto-minor">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-proto-minor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-resp-proto-minor" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1188" title="View source at line 1188">Source</a></span></div>
<div class="doc-body">

The HTTP minor version of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-reason">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-reason</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-resp-reason" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1180" title="View source at line 1180">Source</a></span></div>
<div class="doc-body">

The reason phrase of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-status">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-status</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-resp-status" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1176" title="View source at line 1176">Source</a></span></div>
<div class="doc-body">

The HTTP status code of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-trailers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-trailers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-resp-trailers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1208" title="View source at line 1208">Source</a></span></div>
<div class="doc-body">

The trailing headers of a response.

</div>
</article>

<article class="doc-entry" id="v-resp-with-body">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-with-body</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-with-body" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1249" title="View source at line 1249">Source</a></span></div>
<div class="doc-body">

Return a response with its body bytes replaced.

</div>
</article>

<article class="doc-entry" id="v-resp-with-header">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-with-header</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-with-header" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1234" title="View source at line 1234">Source</a></span></div>
<div class="doc-body">

Return a response with a header replaced.

</div>
</article>

<article class="doc-entry" id="v-resp-with-headers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-with-headers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-with-headers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1244" title="View source at line 1244">Source</a></span></div>
<div class="doc-body">

Return a response with its entire header map replaced.

</div>
</article>

<article class="doc-entry" id="v-resp-with-reason">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-with-reason</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-with-reason" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1229" title="View source at line 1229">Source</a></span></div>
<div class="doc-body">

Return a response with an explicit reason phrase.

</div>
</article>

<article class="doc-entry" id="v-resp-with-status">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-with-status</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-with-status" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1224" title="View source at line 1224">Source</a></span></div>
<div class="doc-body">

Return a response with an updated status code and matching default reason phrase.

</div>
</article>

<article class="doc-entry" id="v-resp-with-trailers">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">resp-with-trailers</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-resp-with-trailers" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1254" title="View source at line 1254">Source</a></span></div>
<div class="doc-body">

Return a response with its trailers replaced.

</div>
</article>

<article class="doc-entry" id="v-response-bytes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">response-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-response-bytes" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1154" title="View source at line 1154">Source</a></span></div>
<div class="doc-body">

Build an HTTP/1.1 response with an explicit Content-Type and body bytes.

</div>
</article>

<article class="doc-entry" id="v-response-error">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">response-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-response-error" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1160" title="View source at line 1160">Source</a></span></div>
<div class="doc-body">

Build a standard plain-text error response with X-Content-Type-Options: nosniff.

</div>
</article>

<article class="doc-entry" id="v-response-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">response-new</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-response-new" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1143" title="View source at line 1143">Source</a></span></div>
<div class="doc-body">

Build an HTTP/1.1 response with status code, headers and body bytes.

</div>
</article>

<article class="doc-entry" id="v-response-redirect">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">response-redirect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-response-redirect" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1167" title="View source at line 1167">Source</a></span></div>
<div class="doc-body">

Build an HTTP redirect response with Location header.

</div>
</article>

<article class="doc-entry" id="v-response-text">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">response-text</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-WireResponse" title="text/http.WireResponse">WireResponse</a></code><span class="doc-sig-links"><a href="#v-response-text" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L1148" title="View source at line 1148">Source</a></span></div>
<div class="doc-body">

Build a UTF-8 plain text HTTP/1.1 response.

</div>
</article>

<article class="doc-entry" id="v-set-cookie">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">set-cookie</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/cookie/#t-Cookie" title="text/cookie.Cookie">Cookie</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Header" title="text/http.Header">Header</a></code><span class="doc-sig-links"><a href="#v-set-cookie" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L790" title="View source at line 790">Source</a></span></div>
<div class="doc-body">

Append a Set-Cookie header for a Cookie value when valid to serialize.

</div>
</article>

<article class="doc-entry" id="v-status-accepted">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-accepted</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-accepted" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L111" title="View source at line 111">Source</a></span></div>
<div class="doc-body">

HTTP 202 Accepted.

</div>
</article>

<article class="doc-entry" id="v-status-already-reported">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-already-reported</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-already-reported" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L135" title="View source at line 135">Source</a></span></div>
<div class="doc-body">

HTTP 208 Already Reported.

</div>
</article>

<article class="doc-entry" id="v-status-bad-gateway">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-bad-gateway</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-bad-gateway" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L299" title="View source at line 299">Source</a></span></div>
<div class="doc-body">

HTTP 502 Bad Gateway.

</div>
</article>

<article class="doc-entry" id="v-status-bad-request">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-bad-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-bad-request" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L175" title="View source at line 175">Source</a></span></div>
<div class="doc-body">

HTTP 400 Bad Request.

</div>
</article>

<article class="doc-entry" id="v-status-conflict">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-conflict</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-conflict" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L211" title="View source at line 211">Source</a></span></div>
<div class="doc-body">

HTTP 409 Conflict.

</div>
</article>

<article class="doc-entry" id="v-status-continue">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-continue</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-continue" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L87" title="View source at line 87">Source</a></span></div>
<div class="doc-body">

HTTP 100 Continue.

</div>
</article>

<article class="doc-entry" id="v-status-created">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-created</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-created" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L107" title="View source at line 107">Source</a></span></div>
<div class="doc-body">

HTTP 201 Created.

</div>
</article>

<article class="doc-entry" id="v-status-early-hints">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-early-hints</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-early-hints" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L99" title="View source at line 99">Source</a></span></div>
<div class="doc-body">

HTTP 103 Early Hints.

</div>
</article>

<article class="doc-entry" id="v-status-expectation-failed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-expectation-failed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-expectation-failed" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L243" title="View source at line 243">Source</a></span></div>
<div class="doc-body">

HTTP 417 Expectation Failed.

</div>
</article>

<article class="doc-entry" id="v-status-failed-dependency">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-failed-dependency</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-failed-dependency" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L263" title="View source at line 263">Source</a></span></div>
<div class="doc-body">

HTTP 424 Failed Dependency.

</div>
</article>

<article class="doc-entry" id="v-status-forbidden">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-forbidden</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-forbidden" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L187" title="View source at line 187">Source</a></span></div>
<div class="doc-body">

HTTP 403 Forbidden.

</div>
</article>

<article class="doc-entry" id="v-status-found">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-found</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-found" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L151" title="View source at line 151">Source</a></span></div>
<div class="doc-body">

HTTP 302 Found.

</div>
</article>

<article class="doc-entry" id="v-status-gateway-timeout">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-gateway-timeout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-gateway-timeout" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L307" title="View source at line 307">Source</a></span></div>
<div class="doc-body">

HTTP 504 Gateway Timeout.

</div>
</article>

<article class="doc-entry" id="v-status-gone">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-gone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-gone" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L215" title="View source at line 215">Source</a></span></div>
<div class="doc-body">

HTTP 410 Gone.

</div>
</article>

<article class="doc-entry" id="v-status-im-used">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-im-used</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-im-used" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L139" title="View source at line 139">Source</a></span></div>
<div class="doc-body">

HTTP 226 IM Used.

</div>
</article>

<article class="doc-entry" id="v-status-insufficient-storage">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-insufficient-storage</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-insufficient-storage" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L319" title="View source at line 319">Source</a></span></div>
<div class="doc-body">

HTTP 507 Insufficient Storage.

</div>
</article>

<article class="doc-entry" id="v-status-internal-server-error">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-internal-server-error</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-internal-server-error" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L291" title="View source at line 291">Source</a></span></div>
<div class="doc-body">

HTTP 500 Internal Server Error.

</div>
</article>

<article class="doc-entry" id="v-status-length-required">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-length-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-length-required" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L219" title="View source at line 219">Source</a></span></div>
<div class="doc-body">

HTTP 411 Length Required.

</div>
</article>

<article class="doc-entry" id="v-status-locked">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-locked</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-locked" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L259" title="View source at line 259">Source</a></span></div>
<div class="doc-body">

HTTP 423 Locked.

</div>
</article>

<article class="doc-entry" id="v-status-loop-detected">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-loop-detected</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-loop-detected" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L323" title="View source at line 323">Source</a></span></div>
<div class="doc-body">

HTTP 508 Loop Detected.

</div>
</article>

<article class="doc-entry" id="v-status-method-not-allowed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-method-not-allowed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-method-not-allowed" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L195" title="View source at line 195">Source</a></span></div>
<div class="doc-body">

HTTP 405 Method Not Allowed.

</div>
</article>

<article class="doc-entry" id="v-status-misdirected-request">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-misdirected-request</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-misdirected-request" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L251" title="View source at line 251">Source</a></span></div>
<div class="doc-body">

HTTP 421 Misdirected Request.

</div>
</article>

<article class="doc-entry" id="v-status-moved-permanently">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-moved-permanently</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-moved-permanently" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L147" title="View source at line 147">Source</a></span></div>
<div class="doc-body">

HTTP 301 Moved Permanently.

</div>
</article>

<article class="doc-entry" id="v-status-multi-status">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-multi-status</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-multi-status" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L131" title="View source at line 131">Source</a></span></div>
<div class="doc-body">

HTTP 207 Multi-Status.

</div>
</article>

<article class="doc-entry" id="v-status-multiple-choices">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-multiple-choices</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-multiple-choices" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L143" title="View source at line 143">Source</a></span></div>
<div class="doc-body">

HTTP 300 Multiple Choices.

</div>
</article>

<article class="doc-entry" id="v-status-network-authentication-required">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-network-authentication-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-network-authentication-required" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L331" title="View source at line 331">Source</a></span></div>
<div class="doc-body">

HTTP 511 Network Authentication Required.

</div>
</article>

<article class="doc-entry" id="v-status-no-content">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-no-content</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-no-content" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L119" title="View source at line 119">Source</a></span></div>
<div class="doc-body">

HTTP 204 No Content.

</div>
</article>

<article class="doc-entry" id="v-status-non-authoritative-info">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-non-authoritative-info</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-non-authoritative-info" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L115" title="View source at line 115">Source</a></span></div>
<div class="doc-body">

HTTP 203 Non-Authoritative Information.

</div>
</article>

<article class="doc-entry" id="v-status-not-acceptable">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-not-acceptable</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-not-acceptable" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L199" title="View source at line 199">Source</a></span></div>
<div class="doc-body">

HTTP 406 Not Acceptable.

</div>
</article>

<article class="doc-entry" id="v-status-not-extended">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-not-extended</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-not-extended" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L327" title="View source at line 327">Source</a></span></div>
<div class="doc-body">

HTTP 510 Not Extended.

</div>
</article>

<article class="doc-entry" id="v-status-not-found">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-not-found</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-not-found" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L191" title="View source at line 191">Source</a></span></div>
<div class="doc-body">

HTTP 404 Not Found.

</div>
</article>

<article class="doc-entry" id="v-status-not-implemented">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-not-implemented</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-not-implemented" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L295" title="View source at line 295">Source</a></span></div>
<div class="doc-body">

HTTP 501 Not Implemented.

</div>
</article>

<article class="doc-entry" id="v-status-not-modified">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-not-modified</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-not-modified" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L159" title="View source at line 159">Source</a></span></div>
<div class="doc-body">

HTTP 304 Not Modified.

</div>
</article>

<article class="doc-entry" id="v-status-ok">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-ok</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-ok" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L103" title="View source at line 103">Source</a></span></div>
<div class="doc-body">

HTTP 200 OK.

</div>
</article>

<article class="doc-entry" id="v-status-partial-content">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-partial-content</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-partial-content" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L127" title="View source at line 127">Source</a></span></div>
<div class="doc-body">

HTTP 206 Partial Content.

</div>
</article>

<article class="doc-entry" id="v-status-payment-required">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-payment-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-payment-required" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L183" title="View source at line 183">Source</a></span></div>
<div class="doc-body">

HTTP 402 Payment Required.

</div>
</article>

<article class="doc-entry" id="v-status-permanent-redirect">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-permanent-redirect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-permanent-redirect" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L171" title="View source at line 171">Source</a></span></div>
<div class="doc-body">

HTTP 308 Permanent Redirect.

</div>
</article>

<article class="doc-entry" id="v-status-precondition-failed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-precondition-failed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-precondition-failed" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L223" title="View source at line 223">Source</a></span></div>
<div class="doc-body">

HTTP 412 Precondition Failed.

</div>
</article>

<article class="doc-entry" id="v-status-precondition-required">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-precondition-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-precondition-required" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L275" title="View source at line 275">Source</a></span></div>
<div class="doc-body">

HTTP 428 Precondition Required.

</div>
</article>

<article class="doc-entry" id="v-status-processing">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-processing</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-processing" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L95" title="View source at line 95">Source</a></span></div>
<div class="doc-body">

HTTP 102 Processing.

</div>
</article>

<article class="doc-entry" id="v-status-proxy-auth-required">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-proxy-auth-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-proxy-auth-required" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L203" title="View source at line 203">Source</a></span></div>
<div class="doc-body">

HTTP 407 Proxy Authentication Required.

</div>
</article>

<article class="doc-entry" id="v-status-request-entity-too-large">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-request-entity-too-large</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-request-entity-too-large" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L227" title="View source at line 227">Source</a></span></div>
<div class="doc-body">

HTTP 413 Request Entity Too Large.

</div>
</article>

<article class="doc-entry" id="v-status-request-header-fields-too-large">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-request-header-fields-too-large</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-request-header-fields-too-large" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L283" title="View source at line 283">Source</a></span></div>
<div class="doc-body">

HTTP 431 Request Header Fields Too Large.

</div>
</article>

<article class="doc-entry" id="v-status-request-timeout">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-request-timeout</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-request-timeout" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L207" title="View source at line 207">Source</a></span></div>
<div class="doc-body">

HTTP 408 Request Timeout.

</div>
</article>

<article class="doc-entry" id="v-status-request-uri-too-long">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-request-uri-too-long</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-request-uri-too-long" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L231" title="View source at line 231">Source</a></span></div>
<div class="doc-body">

HTTP 414 Request URI Too Long.

</div>
</article>

<article class="doc-entry" id="v-status-requested-range-not-satisfiable">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-requested-range-not-satisfiable</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-requested-range-not-satisfiable" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L239" title="View source at line 239">Source</a></span></div>
<div class="doc-body">

HTTP 416 Requested Range Not Satisfiable.

</div>
</article>

<article class="doc-entry" id="v-status-reset-content">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-reset-content</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-reset-content" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L123" title="View source at line 123">Source</a></span></div>
<div class="doc-body">

HTTP 205 Reset Content.

</div>
</article>

<article class="doc-entry" id="v-status-see-other">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-see-other</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-see-other" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L155" title="View source at line 155">Source</a></span></div>
<div class="doc-body">

HTTP 303 See Other.

</div>
</article>

<article class="doc-entry" id="v-status-service-unavailable">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-service-unavailable</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-service-unavailable" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L303" title="View source at line 303">Source</a></span></div>
<div class="doc-body">

HTTP 503 Service Unavailable.

</div>
</article>

<article class="doc-entry" id="v-status-switching-protocols">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-switching-protocols</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-switching-protocols" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L91" title="View source at line 91">Source</a></span></div>
<div class="doc-body">

HTTP 101 Switching Protocols.

</div>
</article>

<article class="doc-entry" id="v-status-teapot">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-teapot</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-teapot" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L247" title="View source at line 247">Source</a></span></div>
<div class="doc-body">

HTTP 418 I'm a teapot.

</div>
</article>

<article class="doc-entry" id="v-status-temporary-redirect">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-temporary-redirect</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-temporary-redirect" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L167" title="View source at line 167">Source</a></span></div>
<div class="doc-body">

HTTP 307 Temporary Redirect.

</div>
</article>

<article class="doc-entry" id="v-status-text">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-text</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-status-text" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L335" title="View source at line 335">Source</a></span></div>
<div class="doc-body">

The standard reason phrase for an HTTP status code, or empty text if unknown.

</div>
</article>

<article class="doc-entry" id="v-status-too-early">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-too-early</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-too-early" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L267" title="View source at line 267">Source</a></span></div>
<div class="doc-body">

HTTP 425 Too Early.

</div>
</article>

<article class="doc-entry" id="v-status-too-many-requests">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-too-many-requests</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-too-many-requests" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L279" title="View source at line 279">Source</a></span></div>
<div class="doc-body">

HTTP 429 Too Many Requests.

</div>
</article>

<article class="doc-entry" id="v-status-unauthorized">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-unauthorized</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-unauthorized" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L179" title="View source at line 179">Source</a></span></div>
<div class="doc-body">

HTTP 401 Unauthorized.

</div>
</article>

<article class="doc-entry" id="v-status-unavailable-for-legal-reasons">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-unavailable-for-legal-reasons</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-unavailable-for-legal-reasons" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L287" title="View source at line 287">Source</a></span></div>
<div class="doc-body">

HTTP 451 Unavailable For Legal Reasons.

</div>
</article>

<article class="doc-entry" id="v-status-unprocessable-entity">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-unprocessable-entity</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-unprocessable-entity" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L255" title="View source at line 255">Source</a></span></div>
<div class="doc-body">

HTTP 422 Unprocessable Entity.

</div>
</article>

<article class="doc-entry" id="v-status-unsupported-media-type">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-unsupported-media-type</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-unsupported-media-type" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L235" title="View source at line 235">Source</a></span></div>
<div class="doc-body">

HTTP 415 Unsupported Media Type.

</div>
</article>

<article class="doc-entry" id="v-status-upgrade-required">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-upgrade-required</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-upgrade-required" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L271" title="View source at line 271">Source</a></span></div>
<div class="doc-body">

HTTP 426 Upgrade Required.

</div>
</article>

<article class="doc-entry" id="v-status-use-proxy">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-use-proxy</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-use-proxy" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L163" title="View source at line 163">Source</a></span></div>
<div class="doc-body">

HTTP 305 Use Proxy.

</div>
</article>

<article class="doc-entry" id="v-status-variant-also-negotiates">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-variant-also-negotiates</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-variant-also-negotiates" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L315" title="View source at line 315">Source</a></span></div>
<div class="doc-body">

HTTP 506 Variant Also Negotiates.

</div>
</article>

<article class="doc-entry" id="v-status-version-not-supported">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">status-version-not-supported</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-status-version-not-supported" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L311" title="View source at line 311">Source</a></span></div>
<div class="doc-body">

HTTP 505 HTTP Version Not Supported.

</div>
</article>

<article class="doc-entry" id="v-version-major">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">version-major</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-version-major" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L813" title="View source at line 813">Source</a></span></div>
<div class="doc-body">

The major version number.

</div>
</article>

<article class="doc-entry" id="v-version-minor">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">version-minor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-version-minor" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L817" title="View source at line 817">Source</a></span></div>
<div class="doc-body">

The minor version number.

</div>
</article>

<article class="doc-entry" id="v-version-string">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">version-string</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/http/#t-Version" title="text/http.Version">Version</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-version-string" title="Permalink">#</a><a href="/packages/stdlib/text/http/source/#L821" title="View source at line 821">Source</a></span></div>
<div class="doc-body">

Render an HTTP version token such as "HTTP/1.1".

</div>
</article>
