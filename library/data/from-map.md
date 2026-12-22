# data/from-map

The opt-in map-literal vocabulary used to interpret {key => value} at the expected container type.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/from-map</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/from-map/source/">View source</a><a href="/packages/search/?q=%2Bdata/from-map">Search module</a><a href="/reference-sources/data/from-map.cinch" download="from-map.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/list](list.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.FromMap: the map-literal construction class.

`{k => v}` desugars to `from-map` over a `List (k, v)` of pairs at
the expected type's `FromMap m k v` instance; unconstrained it
defaults to `Map` (surface grammar local amendments section 10).
Instances live with their type (Data.Map, Data.HashMap).

</details>

<details class="doc-synopsis" open><summary>Synopsis (2 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#c-FromMap">FromMap</a><code class="syn-sig"><span class="tok-keyword">signature</span> <strong class="doc-decl-name tok-constructor">FromMap</strong> <span class="tok-variable">m</span> <span class="tok-variable">k</span> <span class="tok-variable">v</span></code></li><li class="syn-sub"><a class="syn-name" href="#m-FromMap-from-map">from-map</a><code class="syn-sig"><strong class="tok-variable">from-map</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">m</span> <span class="tok-variable">k</span> <span class="tok-variable">v</span>. (<span class="tok-variable">dict</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/from-map/#c-FromMap" title="data/from-map.FromMap">FromMap</a> <span class="tok-variable">m</span> <span class="tok-variable">k</span> <span class="tok-variable">v</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<span class="tok-variable">k</span>, <span class="tok-variable">v</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">m</span></code></li></ul>
</details>

# Signatures

<article class="doc-entry" id="c-FromMap">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">signature</span> <strong class="doc-decl-name tok-constructor">FromMap</strong> <span class="tok-variable">m</span> <span class="tok-variable">k</span> <span class="tok-variable">v</span></code><span class="doc-sig-links"><a href="#c-FromMap" title="Permalink">#</a><a href="/packages/stdlib/data/from-map/source/#L12" title="View source at line 12">Source</a></span></div>
<div class="doc-body">
<div class="doc-children"><h4>Methods</h4><ul><li id="m-FromMap-from-map"><div class="doc-method-row"><code><strong class="tok-variable">from-map</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">m</span> <span class="tok-variable">k</span> <span class="tok-variable">v</span>. (<span class="tok-variable">dict</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/from-map/#c-FromMap" title="data/from-map.FromMap">FromMap</a> <span class="tok-variable">m</span> <span class="tok-variable">k</span> <span class="tok-variable">v</span>) <span class="tok-operator">=&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/list/#t-List" title="data/core.List">List</a> (<span class="tok-variable">k</span>, <span class="tok-variable">v</span>) <span class="tok-operator">-&gt;</span> <span class="tok-variable">m</span></code><span class="doc-sig-links"><a href="#m-FromMap-from-map" title="Permalink">#</a><a href="/packages/stdlib/data/from-map/source/#L13">Source</a></span></div></li></ul></div>
<details class="doc-instances"><summary>Instances (2)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/from-map/#c-FromMap" title="data/from-map.FromMap">FromMap</a> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/hash-map/#t-HashMap" title="data/hash-map.HashMap">HashMap</a> <span class="tok-variable">k</span>) <span class="tok-variable">v</span>) <span class="tok-variable">k</span> <span class="tok-variable">v</span></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/hash-map/#instances">data/hash-map</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/from-map/#c-FromMap" title="data/from-map.FromMap">FromMap</a> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/map/#t-Map" title="data/map.Map">Map</a> <span class="tok-variable">k</span>) <span class="tok-variable">v</span>) <span class="tok-variable">k</span> <span class="tok-variable">v</span></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/map/#instances">data/map</a></span></li></ul></details>
</div>
</article>
