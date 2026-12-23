# data/hash

Hashing vocabulary and admitted hash implementations for keys.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/hash</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/hash/source/">View source</a><a href="/packages/search/?q=%2Bdata/hash">Search module</a><a href="/reference-sources/data/hash.cinch" download="hash.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

<details class="doc-notes"><summary>Module notes</summary>

Data.Hash: the hashing class.

`hash` maps a key to a `Nat` bucket digest. The class law is
consistency with `Eq` (asserted over sample values in
seed/tests/prelude_split.rs, and over every shipped key type
in seed/tests/lib_hash_keys.rs):
  x == y implies hash x == hash y
Equality without a common hash is a broken key, so every keyed
structure states both constraints (Data.HashMap does).

`Symbol` hashing (design/base-library.md) is identity-based and
trivial: a `Symbol` is a word handle to a process-wide interned name
(primitive types specification section 1), so its identity IS its
hash. Data.Symbol is now that home; because nothing exposes a cell
handle as data, the instance there hashes the interned name's bytes,
which is the reachable stand-in for the identity and the only digest
that is reproducible across runs.

Instance homes. The ownership rule is "instances live with their
type": the instances live in the carriers' vocabulary modules
(Data.Nat, Data.Int, Data.Bool, Data.Char, Data.String, Data.Bytes,
Data.Symbol, Data.Rational). The class needs only builtin types
(`hash :: a -> Nat`), so the class home sits at the bottom of the
module order.

</details>

<details class="doc-synopsis" open><summary>Synopsis (2 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#c-Hash">Hash</a><code class="syn-sig"><span class="tok-keyword">signature</span> <strong class="doc-decl-name tok-constructor">Hash</strong> <span class="tok-variable">a</span></code></li><li class="syn-sub"><a class="syn-name" href="#m-Hash-hash">hash</a><code class="syn-sig"><strong class="tok-variable">hash</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">dict</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li></ul>
</details>

# Signatures

<article class="doc-entry" id="c-Hash">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">signature</span> <strong class="doc-decl-name tok-constructor">Hash</strong> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#c-Hash" title="Permalink">#</a><a href="/packages/stdlib/data/hash/source/#L28" title="View source at line 28">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Methods</h4><ul><li id="m-Hash-hash"><div class="doc-method-row"><code><strong class="tok-variable">hash</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-variable">dict</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#m-Hash-hash" title="Permalink">#</a><a href="/packages/stdlib/data/hash/source/#L29">Source</a></span></div></li></ul></div>
<details class="doc-instances"><summary>Instances (14)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/bool/#instances">data/bool</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/bytes/#instances">data/bytes</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/char/" title="Char">Char</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/char/#instances">data/char</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/int/" title="Int">Int</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/int/#instances">data/int</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/nat/#instances">data/nat</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/net-ip/#t-Addr" title="data/net-ip.Addr">Addr</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/net-ip/#instances">data/net-ip</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/net-ip/#t-AddrPort" title="data/net-ip.AddrPort">AddrPort</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/net-ip/#instances">data/net-ip</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/net-ip/#t-Prefix" title="data/net-ip.Prefix">Prefix</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/net-ip/#instances">data/net-ip</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/rational/#t-Rational" title="data/rational.Rational">Rational</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/rational/#instances">data/rational</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/string/#instances">data/string</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/symbol/" title="Symbol">Symbol</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/symbol/#instances">data/symbol</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/uuid/#t-Uuid" title="data/uuid.Uuid">Uuid</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/uuid/#instances">data/uuid</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/text/json/types/#t-Key" title="text/json/types.Key">Key</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/text/json/types/#instances">text/json/types</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash/#c-Hash" title="data/hash.Hash">Hash</a> <span class="tok-constructor">MimeKey</span></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/text/mime/#instances">text/mime</a></span></li></ul></details>
</div>
</article>
