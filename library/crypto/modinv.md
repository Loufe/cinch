# crypto/modinv

Constant-time inversion modulo an odd number of at most 256 bits.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import crypto/modinv</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/crypto/modinv/source/">View source</a><a href="/packages/search/?q=%2Bcrypto/modinv">Search module</a><a href="/reference-sources/crypto/modinv.cinch" download="modinv.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/arithmetic](../algebra/arithmetic.md), [algebra/bits](../algebra/bits.md), [data/machine](../data/machine.md), [data/wide](../data/wide.md).

<details class="doc-notes"><summary>Module notes</summary>

Constant-time inversion modulo an odd number of at most 256 bits.
The method is Bernstein and Yang's division steps ("Fast constant-time gcd
computation and modular inversion", 2019). Each step halves one of two
numbers that start as the modulus and the input, and 590 steps bring any pair
of that size to its greatest common divisor. The steps are taken 59 at a
time on the low 62 bits alone, which yields a two-by-two transition; the
transition is then applied once to the full numbers and once to the two
coefficients that track the inverse modulo m. Numbers are five signed limbs
of 62 bits, so a row of the transition fits a 128-bit accumulator.

Every input takes the same sequence of operations: there is no branch or
memory access that depends on the value inverted. An inversion costs about
as much as twenty field multiplications, where the exponentiation it
replaces costs more than two hundred and fifty.

</details>

<details class="doc-synopsis" open><summary>Synopsis (4 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Modulus">Modulus</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Modulus</strong></code></li><li><a class="syn-name" href="#t-Words">Words</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Words</strong></code></li><li><a class="syn-name" href="#v-invert">invert</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">invert</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Modulus" title="crypto/modinv.Modulus">Modulus</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a></code></li><li><a class="syn-name" href="#v-modulus">modulus</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">modulus</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Modulus" title="crypto/modinv.Modulus">Modulus</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Modulus">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Modulus</strong></code><span class="doc-sig-links"><a href="#t-Modulus" title="Permalink">#</a><a href="/packages/stdlib/crypto/modinv/source/#L44" title="View source at line 44">Source</a></span></div>
<div class="doc-body">

An odd modulus in limbs, with its inverse modulo 2^62.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Modulus"><code><strong class="tok-constructor">Modulus</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Modulus" title="crypto/modinv.Modulus">Modulus</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">modulus0</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">modulus1</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">modulus2</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">modulus3</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">modulus4</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">modulus-inverse</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Words">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Words</strong></code><span class="doc-sig-links"><a href="#t-Words" title="Permalink">#</a><a href="/packages/stdlib/crypto/modinv/source/#L25" title="View source at line 25">Source</a></span></div>
<div class="doc-body">

A 256-bit number as four 64-bit words, least significant first.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Words"><code><strong class="tok-constructor">Words</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a></code></li></ul></div>
<div class="doc-children"><h4>Fields</h4><ul><li><code><span class="tok-variable">word0</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">word1</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">word2</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li><li><code><span class="tok-variable">word3</span>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="U64">U64</a></code></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-invert">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">invert</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Modulus" title="crypto/modinv.Modulus">Modulus</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a></code><span class="doc-sig-links"><a href="#v-invert" title="Permalink">#</a><a href="/packages/stdlib/crypto/modinv/source/#L70" title="View source at line 70">Source</a></span></div>
<div class="doc-body">

The inverse of x modulo m for x in [0, m); the inverse of zero is zero.

</div>
</article>

<article class="doc-entry" id="v-modulus">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">modulus</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Words" title="crypto/modinv.Words">Words</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/crypto/modinv/#t-Modulus" title="crypto/modinv.Modulus">Modulus</a></code><span class="doc-sig-links"><a href="#v-modulus" title="Permalink">#</a><a href="/packages/stdlib/crypto/modinv/source/#L65" title="View source at line 65">Source</a></span></div>
<div class="doc-body">

Prepare an odd modulus of at most 256 bits.

</div>
</article>
