# data/time/zoned

Instants paired with a time zone, with civil field access.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/time/zoned</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/time/zoned/source/">View source</a><a href="/packages/search/?q=%2Bdata/time/zoned">Search module</a><a href="/reference-sources/data/time/zoned.cinch" download="zoned.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [data/bool](../bool.md), [data/machine](../machine.md), [data/option](../option.md), [data/ordering](../ordering.md), [data/result](../result.md), [data/string](../string.md), [data/time/date](date.md), [data/time/date-time](date-time.md), [data/time/offset](offset.md), [data/time/time-of-day](time-of-day.md), [data/time/timestamp](timestamp.md), [data/time/weekday](weekday.md), [data/time/zone](zone.md), [relation/eq](../../relation/eq.md), [relation/ord](../../relation/ord.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Time.Zoned: an instant in a place
(design/datetime.md, layer L2, lane C).

A `Zoned` is a `Timestamp` together with the `TimeZone` it is to be
read in, with that reading (the offset in force and the civil
date-time) computed once and kept. It is what "2026-11-01 17:30 in
New York" means: unlike a civil `DateTime` it names one instant,
and unlike a `Timestamp` it knows how to show itself and what
"tomorrow" is.

REPRESENTATION. Four fields behind the private constructor
`MkZoned`: the instant, the zone, and the cached `Offset` and
`DateTime` (section 4 of the design note). The constructor is not
exported, so the cache cannot disagree with the instant.

Design law shape. INVARIANT: for every `Zoned` value `x`,
`zoned-offset x` is `zone-offset-at (zoned-time-zone x)
(zoned-timestamp x)` and `zoned-datetime x` is the civil reading of
the instant at that offset. `zoned-from-timestamp` is total and
`zoned-timestamp (zoned-from-timestamp z t)` is `t`.
`zoned-from-datetime s z d` resolves the civil reading with the
strategy `s` (T4; `Data.Time.Zone.Types`' table): when it answers
`Ok x` and `d` is not in a gap, `zoned-datetime x` is `d`; in a gap
`d` does not exist and the result reads as the shifted time (see
the table). `zoned-with-time-zone` keeps the instant.
`zoned-start-of-day x` is the first instant whose civil date in the
zone is `x`'s: midnight when midnight exists, its first occurrence
when it occurs twice, and the instant the clocks jumped when the
day begins inside a gap (so 01:00 in America/Santiago on the day
daylight time begins). Equality is the instant AND the zone's name;
`zoned-cmp` orders by the instant alone.

NAMED REFUSALS:
  - a silent disambiguation (T4): `zoned-from-datetime` takes the
    strategy; the named forms carry it.
  - an `Ord` instance: the order is on instants and equality also
    looks at the zone, so `Ord` would call two values neither less
    nor greater yet unequal. `zoned-cmp` is the instant order.
  - equality of zones by their rules: names are compared (two
    lookups of one name agree; a zone and its alias do not).
  - arithmetic and rounding: `Data.Time.Zoned.Arithmetic` (lane F).
  - text: `Text.Time.Rfc9557` (lane F).
  - lookup of the zone by name, and "now": `Effect.Time.Zone`.

</details>

<details class="doc-synopsis"><summary>Synopsis (27 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Zoned">Zoned</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Zoned</strong></code></li><li><a class="syn-name" href="#v-abbreviation">abbreviation</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abbreviation</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code></li><li><a class="syn-name" href="#v-cmp">cmp</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">cmp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code></li><li><a class="syn-name" href="#v-date">date</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">date</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a></code></li><li><a class="syn-name" href="#v-datetime">datetime</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">datetime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a></code></li><li><a class="syn-name" href="#v-day">day</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">day</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 1) 31) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-from-datetime">from-datetime</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-datetime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-Disambiguation" title="data/time/zone/types.Disambiguation">Disambiguation</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-from-datetime-compatible">from-datetime-compatible</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-datetime-compatible</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-from-datetime-earlier">from-datetime-earlier</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-datetime-earlier</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-from-datetime-later">from-datetime-later</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-datetime-later</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-from-datetime-reject">from-datetime-reject</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-datetime-reject</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-from-timestamp">from-timestamp</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-timestamp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/timestamp/#t-Timestamp" title="data/time/timestamp.Timestamp">Timestamp</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-hour">hour</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">hour</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 23) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-info">info</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">info</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-OffsetInfo" title="data/time/zone/types.OffsetInfo">OffsetInfo</a></code></li><li><a class="syn-name" href="#v-is-dst">is-dst</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-dst</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-minute">minute</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">minute</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 59) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-month">month</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">month</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 1) 12) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-offset">offset</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">offset</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/offset/#t-Offset" title="data/time/offset.Offset">Offset</a></code></li><li><a class="syn-name" href="#v-second">second</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">second</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 59) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-start-of-day">start-of-day</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">start-of-day</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-subsec-nanosecond">subsec-nanosecond</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">subsec-nanosecond</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 999999999) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-time-of-day">time-of-day</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">time-of-day</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/time-of-day/#t-TimeOfDay" title="data/time/time-of-day.TimeOfDay">TimeOfDay</a></code></li><li><a class="syn-name" href="#v-time-zone">time-zone</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">time-zone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a></code></li><li><a class="syn-name" href="#v-timestamp">timestamp</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">timestamp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/timestamp/#t-Timestamp" title="data/time/timestamp.Timestamp">Timestamp</a></code></li><li><a class="syn-name" href="#v-weekday">weekday</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">weekday</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/weekday/#t-Weekday" title="data/time/weekday.Weekday">Weekday</a></code></li><li><a class="syn-name" href="#v-with-time-zone">with-time-zone</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-time-zone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code></li><li><a class="syn-name" href="#v-year">year</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">year</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -9999) 9999) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Zoned">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Zoned</strong></code><span class="doc-sig-links"><a href="#t-Zoned" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L81" title="View source at line 81">Source</a></span></div>
<div class="doc-body">

Instant, zone, cached offset and civil reading (the invariant in
the header). Not exported.

<details class="doc-instances"><summary>Instances (1)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/time/zoned/#instances">data/time/zoned</a></span></li></ul></details>
</div>
</article>

# Values

<article class="doc-entry" id="v-abbreviation">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abbreviation</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/string/#t-String" title="data/string.String">String</a></code><span class="doc-sig-links"><a href="#v-abbreviation" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L145" title="View source at line 145">Source</a></span></div>
</article>

<article class="doc-entry" id="v-cmp">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">cmp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code><span class="doc-sig-links"><a href="#v-cmp" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L225" title="View source at line 225">Source</a></span></div>
<div class="doc-body">

The order of the instants (the zones are not consulted).

</div>
</article>

<article class="doc-entry" id="v-date">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">date</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a></code><span class="doc-sig-links"><a href="#v-date" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L148" title="View source at line 148">Source</a></span></div>
</article>

<article class="doc-entry" id="v-datetime">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">datetime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a></code><span class="doc-sig-links"><a href="#v-datetime" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L133" title="View source at line 133">Source</a></span></div>
</article>

<article class="doc-entry" id="v-day">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">day</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 1) 31) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-day" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L160" title="View source at line 160">Source</a></span></div>
</article>

<article class="doc-entry" id="v-from-datetime">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-datetime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-Disambiguation" title="data/time/zone/types.Disambiguation">Disambiguation</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-from-datetime" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L100" title="View source at line 100">Source</a></span></div>
<div class="doc-body">

A civil reading in a zone, by the given strategy. `Err` when
`Reject` meets a gap or a fold, or the instant is outside the
timestamp range. The result is rebuilt from the instant, so the
invariant holds whatever the reading was (in a gap the cached
reading is the shifted one, not the argument).

</div>
</article>

<article class="doc-entry" id="v-from-datetime-compatible">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-datetime-compatible</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-from-datetime-compatible" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L105" title="View source at line 105">Source</a></span></div>
</article>

<article class="doc-entry" id="v-from-datetime-earlier">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-datetime-earlier</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-from-datetime-earlier" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L108" title="View source at line 108">Source</a></span></div>
</article>

<article class="doc-entry" id="v-from-datetime-later">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-datetime-later</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-from-datetime-later" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L111" title="View source at line 111">Source</a></span></div>
</article>

<article class="doc-entry" id="v-from-datetime-reject">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-datetime-reject</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-AmbiguityError" title="data/time/zone/types.AmbiguityError">AmbiguityError</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-from-datetime-reject" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L114" title="View source at line 114">Source</a></span></div>
</article>

<article class="doc-entry" id="v-from-timestamp">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-timestamp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/timestamp/#t-Timestamp" title="data/time/timestamp.Timestamp">Timestamp</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-from-timestamp" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L90" title="View source at line 90">Source</a></span></div>
<div class="doc-body">

An instant read in a zone. Total: every instant has one offset in
every zone and a civil reading at every offset.

</div>
</article>

<article class="doc-entry" id="v-hour">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">hour</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 23) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-hour" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L166" title="View source at line 166">Source</a></span></div>
</article>

<article class="doc-entry" id="v-info">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">info</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/types/#t-OffsetInfo" title="data/time/zone/types.OffsetInfo">OffsetInfo</a></code><span class="doc-sig-links"><a href="#v-info" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L139" title="View source at line 139">Source</a></span></div>
<div class="doc-body">

Offset, daylight flag and abbreviation at the instant (looked up;
only the offset is cached).

</div>
</article>

<article class="doc-entry" id="v-is-dst">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-dst</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-dst" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L142" title="View source at line 142">Source</a></span></div>
</article>

<article class="doc-entry" id="v-minute">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">minute</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 59) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-minute" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L169" title="View source at line 169">Source</a></span></div>
</article>

<article class="doc-entry" id="v-month">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">month</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 1) 12) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-month" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L157" title="View source at line 157">Source</a></span></div>
</article>

<article class="doc-entry" id="v-offset">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">offset</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/offset/#t-Offset" title="data/time/offset.Offset">Offset</a></code><span class="doc-sig-links"><a href="#v-offset" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L129" title="View source at line 129">Source</a></span></div>
</article>

<article class="doc-entry" id="v-second">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">second</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 59) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-second" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L172" title="View source at line 172">Source</a></span></div>
</article>

<article class="doc-entry" id="v-start-of-day">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">start-of-day</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-start-of-day" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L200" title="View source at line 200">Source</a></span></div>
<div class="doc-body">

The first instant of `x`'s civil day in its zone (the header's
law). `None` only when that instant is before the timestamp
range (the first day of the range).

Midnight of the day is resolved: one occurrence is the answer; of
two (a fold over midnight) the earlier is the first instant of
the day. In a gap, midnight was skipped and the day begins at the
transition that skipped it: reading midnight with the offset
AFTER the gap gives an instant before that transition and less
than a gap's length from it, so the transition is the next one
after that instant. (Shifting midnight forward by the gap's
length, the "compatible" reading, is only right when the gap
begins exactly at midnight.) The fallback arm, a gap with no
transition after it, cannot occur and reads as "compatible".

</div>
</article>

<article class="doc-entry" id="v-subsec-nanosecond">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">subsec-nanosecond</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> 0) 999999999) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-subsec-nanosecond" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L175" title="View source at line 175">Source</a></span></div>
</article>

<article class="doc-entry" id="v-time-of-day">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">time-of-day</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/time-of-day/#t-TimeOfDay" title="data/time/time-of-day.TimeOfDay">TimeOfDay</a></code><span class="doc-sig-links"><a href="#v-time-of-day" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L151" title="View source at line 151">Source</a></span></div>
</article>

<article class="doc-entry" id="v-time-zone">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">time-zone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a></code><span class="doc-sig-links"><a href="#v-time-zone" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L125" title="View source at line 125">Source</a></span></div>
</article>

<article class="doc-entry" id="v-timestamp">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">timestamp</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/timestamp/#t-Timestamp" title="data/time/timestamp.Timestamp">Timestamp</a></code><span class="doc-sig-links"><a href="#v-timestamp" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L121" title="View source at line 121">Source</a></span></div>
</article>

<article class="doc-entry" id="v-weekday">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">weekday</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/weekday/#t-Weekday" title="data/time/weekday.Weekday">Weekday</a></code><span class="doc-sig-links"><a href="#v-weekday" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L163" title="View source at line 163">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-time-zone">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-time-zone</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zone/#t-Zone" title="data/time/zone.Zone">Zone</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code><span class="doc-sig-links"><a href="#v-with-time-zone" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L183" title="View source at line 183">Source</a></span></div>
<div class="doc-body">

The same instant read in another zone.

</div>
</article>

<article class="doc-entry" id="v-year">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">year</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -9999) 9999) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-year" title="Permalink">#</a><a href="/packages/stdlib/data/time/zoned/source/#L154" title="View source at line 154">Source</a></span></div>
</article>

# Instances

Exported checked instances declared in this module. For law checking, see [rewrites and optimization](../../../reference/12-rewrites-and-optimization.md).

<ul class="doc-module-instances">
<li id="i-Eq_Zoned"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/relation/eq/#c-Eq" title="relation/eq.Eq">Eq</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/zoned/#t-Zoned" title="data/time/zoned.Zoned">Zoned</a></code> <span class="doc-inst-meta">Implicit · <code>data/time/zoned.Eq_Zoned</code></span><div class="doc-child-prose">The same instant in a zone of the same name.</div></li>
</ul>
