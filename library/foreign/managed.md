# foreign/managed

Reference-counted handles for external memory, whose reclaimer runs when the last reference drops.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import foreign/managed</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/foreign/managed/source/">View source</a><a href="/packages/search/?q=%2Bforeign/managed">Search module</a><a href="/reference-sources/foreign/managed.cinch" download="managed.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

<details class="doc-notes"><summary>Module notes</summary>

Foreign.Managed: payload-polymorphic external reclamation.

`Managed a` / `LocalManaged a` are Perceus-refcounted `KIND_FINALIZED`
handles: their reclaimer closure runs when the last reference drops.
`Managed a` may cross a task boundary when `a` is Share; `LocalManaged a`
never does. `Owned a` is affine (`%aff`): its single owner deterministically
reclaims or disarms it with `owned-into-raw`.

`with-managed` / `with-owned` lend `Ref a` to their callback, so the
carrier stays alive across the whole call; `with-owned-mut` provides an
exclusive `Mut a` view whose mutations persist in the payload.

</details>

<details class="doc-synopsis" open><summary>Synopsis (11 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-ReclaimFn">ReclaimFn</a><code class="syn-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">ReclaimFn</strong> <span class="tok-variable">a</span> = <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-keep-alive">keep-alive</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">keep-alive</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code></li><li><a class="syn-name" href="#v-local-new">local-new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">local-new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a>) <span class="tok-operator">-&gt;</span> <span class="tok-constructor">LocalManaged</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Share</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a>) <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Managed</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-owned-into-raw">owned-into-raw</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">owned-into-raw</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-constructor">Owned</span> <span class="tok-variable">a</span> <span class="tok-keyword">%1</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-owned-new">owned-new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">owned-new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-keyword">%1</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a>) <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Owned</span> <span class="tok-variable">a</span></code></li><li><a class="syn-name" href="#v-with-alive">with-alive</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-alive</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span></code></li><li><a class="syn-name" href="#v-with-local-managed">with-local-managed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-local-managed</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">r</span> (<span class="tok-constructor">LocalManaged</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code></li><li><a class="syn-name" href="#v-with-managed">with-managed</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-managed</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">r</span> (<span class="tok-constructor">Managed</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code></li><li><a class="syn-name" href="#v-with-owned">with-owned</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-owned</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">r</span> (<span class="tok-constructor">Owned</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code></li><li><a class="syn-name" href="#v-with-owned-mut">with-owned-mut</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-owned-mut</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span> (<span class="tok-constructor">Owned</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-ReclaimFn">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">type</span> <strong class="doc-decl-name tok-constructor">ReclaimFn</strong> <span class="tok-variable">a</span> = <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#t-ReclaimFn" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L18" title="View source at line 18">Source</a></span></div>
<div class="doc-body">

A pure reclaimer receives the payload, never the dying wrapper.

</div>
</article>

# Values

<article class="doc-entry" id="v-keep-alive">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">keep-alive</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a></code><span class="doc-sig-links"><a href="#v-keep-alive" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L31" title="View source at line 31">Source</a></span></div>
<div class="doc-body">

Zero-instruction Perceus FFI keep-alive barrier: borrows `x` so its
reference count cannot drop to zero before this point.

</div>
</article>

<article class="doc-entry" id="v-local-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">local-new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a>) <span class="tok-operator">-&gt;</span> <span class="tok-constructor">LocalManaged</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-local-new" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L39" title="View source at line 39">Source</a></span></div>
<div class="doc-body">

Construct a thread-local managed resource (`!Share`).

</div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. (<span class="tok-constructor">Share</span> <span class="tok-variable">a</span>) <span class="tok-operator">=&gt;</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a>) <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Managed</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L35" title="View source at line 35">Source</a></span></div>
<div class="doc-body">

Construct a shared managed resource. Requires `Share a` so a task that
receives the handle can also mark its payload subgraph atomic.

</div>
</article>

<article class="doc-entry" id="v-owned-into-raw">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">owned-into-raw</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-constructor">Owned</span> <span class="tok-variable">a</span> <span class="tok-keyword">%1</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-owned-into-raw" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L63" title="View source at line 63">Source</a></span></div>
<div class="doc-body">

Disarm an owned resource's reclaimer and return its payload.

</div>
</article>

<article class="doc-entry" id="v-owned-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">owned-new</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span>. <span class="tok-variable">a</span> <span class="tok-keyword">%1</span> <span class="tok-operator">-&gt;</span> (<span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/reference/04-types-and-kinds/" title="Unit">Unit</a>) <span class="tok-operator">-&gt;</span> <span class="tok-constructor">Owned</span> <span class="tok-variable">a</span></code><span class="doc-sig-links"><a href="#v-owned-new" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L43" title="View source at line 43">Source</a></span></div>
<div class="doc-body">

Construct an affine (`%aff`) owned resource.

</div>
</article>

<article class="doc-entry" id="v-with-alive">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-alive</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <span class="tok-variable">b</span></code><span class="doc-sig-links"><a href="#v-with-alive" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L69" title="View source at line 69">Source</a></span></div>
<div class="doc-body">

Return `y` while holding a live Perceus reference to `x` until `y` has
been evaluated (e.g. `with-alive buf (c-call (bytes-data buf))`).

</div>
</article>

<article class="doc-entry" id="v-with-local-managed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-local-managed</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">r</span> (<span class="tok-constructor">LocalManaged</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code><span class="doc-sig-links"><a href="#v-with-local-managed" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L51" title="View source at line 51">Source</a></span></div>
<div class="doc-body">

Borrow a local managed resource's payload for the duration of `f`.

</div>
</article>

<article class="doc-entry" id="v-with-managed">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-managed</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">r</span> (<span class="tok-constructor">Managed</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code><span class="doc-sig-links"><a href="#v-with-managed" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L47" title="View source at line 47">Source</a></span></div>
<div class="doc-body">

Borrow a managed resource's payload for the duration of `f`.

</div>
</article>

<article class="doc-entry" id="v-with-owned">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-owned</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">r</span> (<span class="tok-constructor">Owned</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Ref">Ref</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code><span class="doc-sig-links"><a href="#v-with-owned" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L55" title="View source at line 55">Source</a></span></div>
<div class="doc-body">

Borrow an owned resource's payload for the duration of `f`.

</div>
</article>

<article class="doc-entry" id="v-with-owned-mut">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-owned-mut</strong>: <span class="tok-keyword">forall</span> (<span class="tok-variable">r</span>: <span class="tok-constructor">Region</span>) (<span class="tok-variable">e</span>: <span class="tok-constructor">Row</span>) <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">r</span> (<span class="tok-constructor">Owned</span> <span class="tok-variable">a</span>) <span class="tok-operator">-&gt;</span> (<span class="tok-keyword">forall</span> (<span class="tok-variable">s</span>: <span class="tok-constructor">Region</span>). <a class="doc-type-link tok-constructor" href="/reference/10-ownership-and-memory/" title="Mut">Mut</a> <span class="tok-variable">s</span> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span>) <span class="tok-operator">-&gt;</span> [..<span class="tok-variable">e</span>] <span class="tok-variable">b</span></code><span class="doc-sig-links"><a href="#v-with-owned-mut" title="Permalink">#</a><a href="/packages/stdlib/foreign/managed/source/#L59" title="View source at line 59">Source</a></span></div>
<div class="doc-body">

Mutably borrow an owned resource's payload for the duration of `f`.

</div>
</article>
