# image/raster

Gray, gray-alpha, RGB, RGBA and paletted rasters at eight and sixteen bits with pixel access and RGBA conversion.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import image/raster</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/image/raster/source/">View source</a><a href="/packages/search/?q=%2Bimage/raster">Search module</a><a href="/reference-sources/image/raster.cinch" download="raster.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bytes](../data/bytes.md), [data/list](../data/list.md), [data/nat](../data/nat.md).

<details class="doc-notes"><summary>Module notes</summary>

Raster images: a pixel format, dimensions, a row stride and interleaved sample bytes.
Formats cover grayscale, grayscale with alpha, RGB and RGBA at eight or sixteen
bits per sample (sixteen-bit samples are big-endian, as PNG stores them) and
palette indices with an RGBA palette. Alpha is not premultiplied. Pixel access
is bounds-checked and returns non-premultiplied sixteen-bit RGBA, and
raster-to-rgba8 converts any raster to eight-bit RGBA in fresh storage.

</details>

<details class="doc-synopsis" open><summary>Synopsis (13 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-PixelFormat">PixelFormat</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">PixelFormat</strong></code></li><li><a class="syn-name" href="#t-Raster">Raster</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Raster</strong></code></li><li><a class="syn-name" href="#v-format">format</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">format</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code></li><li><a class="syn-name" href="#v-height">height</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">height</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-new">new</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">new</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code></li><li><a class="syn-name" href="#v-palette">palette</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">palette</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-pixel">pixel</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pixel</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code></li><li><a class="syn-name" href="#v-pixel-bytes">pixel-bytes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pixel-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-pixels">pixels</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">pixels</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code></li><li><a class="syn-name" href="#v-raster">raster</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">raster</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code></li><li><a class="syn-name" href="#v-stride">stride</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">stride</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li><li><a class="syn-name" href="#v-to-rgba8">to-rgba8</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-rgba8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code></li><li><a class="syn-name" href="#v-width">width</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">width</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-PixelFormat">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">PixelFormat</strong></code><span class="doc-sig-links"><a href="#t-PixelFormat" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L17" title="View source at line 17">Source</a></span></div>
<div class="doc-body">

How samples are laid out in each pixel.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Gray8"><code><strong class="tok-constructor">Gray8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">One 8-bit gray sample.</div></li><li id="k-Gray16"><code><strong class="tok-constructor">Gray16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">One 16-bit big-endian gray sample.</div></li><li id="k-GrayAlpha8"><code><strong class="tok-constructor">GrayAlpha8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">8-bit gray then 8-bit alpha.</div></li><li id="k-GrayAlpha16"><code><strong class="tok-constructor">GrayAlpha16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">16-bit gray then 16-bit alpha.</div></li><li id="k-Rgb8"><code><strong class="tok-constructor">Rgb8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">8-bit red, green and blue.</div></li><li id="k-Rgb16"><code><strong class="tok-constructor">Rgb16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">16-bit red, green and blue.</div></li><li id="k-Rgba8"><code><strong class="tok-constructor">Rgba8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">8-bit red, green, blue and alpha.</div></li><li id="k-Rgba16"><code><strong class="tok-constructor">Rgba16</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">16-bit red, green, blue and alpha.</div></li><li id="k-Indexed"><code><strong class="tok-constructor">Indexed</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><div class="doc-child-prose">One 8-bit palette index into the raster's RGBA palette.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Raster">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Raster</strong></code><span class="doc-sig-links"><a href="#t-Raster" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L38" title="View source at line 38">Source</a></span></div>
<div class="doc-body">

An image: format, width, height, stride in bytes, pixel bytes and the palette as RGBA quadruples.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Raster"><code><strong class="tok-constructor">Raster</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code><div class="doc-child-prose">Private fields in the order listed above.</div></li></ul></div>
</div>
</article>

# Values

<article class="doc-entry" id="v-format">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">format</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a></code><span class="doc-sig-links"><a href="#v-format" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L66" title="View source at line 66">Source</a></span></div>
<div class="doc-body">

Pixel format.

</div>
</article>

<article class="doc-entry" id="v-height">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">height</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-height" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L74" title="View source at line 74">Source</a></span></div>
<div class="doc-body">

Height in pixels.

</div>
</article>

<article class="doc-entry" id="v-new">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">new</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code><span class="doc-sig-links"><a href="#v-new" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L62" title="View source at line 62">Source</a></span></div>
<div class="doc-body">

A zeroed raster of the given format and size.

</div>
</article>

<article class="doc-entry" id="v-palette">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">palette</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-palette" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L86" title="View source at line 86">Source</a></span></div>
<div class="doc-body">

The palette as RGBA quadruples (empty unless indexed).

</div>
</article>

<article class="doc-entry" id="v-pixel">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pixel</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a>)</code><span class="doc-sig-links"><a href="#v-pixel" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L102" title="View source at line 102">Source</a></span></div>
<div class="doc-body">

Non-premultiplied 16-bit RGBA of the pixel at (x, y); None outside the image.

</div>
</article>

<article class="doc-entry" id="v-pixel-bytes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pixel-bytes</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-pixel-bytes" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L43" title="View source at line 43">Source</a></span></div>
<div class="doc-body">

Bytes per pixel for a format.

</div>
</article>

<article class="doc-entry" id="v-pixels">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">pixels</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a></code><span class="doc-sig-links"><a href="#v-pixels" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L82" title="View source at line 82">Source</a></span></div>
<div class="doc-body">

The pixel bytes (shared; copy before mutating).

</div>
</article>

<article class="doc-entry" id="v-raster">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">raster</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-PixelFormat" title="image/raster.PixelFormat">PixelFormat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bytes/" title="Bytes">Bytes</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code><span class="doc-sig-links"><a href="#v-raster" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L56" title="View source at line 56">Source</a></span></div>
<div class="doc-body">

A raster over existing pixel bytes with a tight stride; None when the bytes are too short.

</div>
</article>

<article class="doc-entry" id="v-stride">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">stride</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-stride" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L78" title="View source at line 78">Source</a></span></div>
<div class="doc-body">

Bytes from one row to the next.

</div>
</article>

<article class="doc-entry" id="v-to-rgba8">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-rgba8</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a></code><span class="doc-sig-links"><a href="#v-to-rgba8" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L126" title="View source at line 126">Source</a></span></div>
<div class="doc-body">

Convert to tightly packed 8-bit RGBA, keeping the high byte of 16-bit samples.

</div>
</article>

<article class="doc-entry" id="v-width">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">width</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/image/raster/#t-Raster" title="image/raster.Raster">Raster</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/nat/" title="Nat">Nat</a></code><span class="doc-sig-links"><a href="#v-width" title="Permalink">#</a><a href="/packages/stdlib/image/raster/source/#L70" title="View source at line 70">Source</a></span></div>
<div class="doc-body">

Width in pixels.

</div>
</article>
