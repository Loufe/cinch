# data/time/span

Calendar-aware spans that keep each unit (years through nanoseconds), with balancing and rounding.

<div class="doc-mod-bar"><div class="doc-mod-bar-primary"><span class="support-tag support-tag--current">cinch/stdlib</span> <code>import data/time/span</code></div><div class="doc-mod-bar-links"><a href="/packages/stdlib/data/time/span/source/">View source</a><a href="/packages/search/?q=%2Bdata/time/span">Search module</a><a href="/reference-sources/data/time/span.cinch" download="span.cinch">Download .cinch</a><a href="/packages/stdlib/">All stdlib modules</a></div></div>

**Dependencies:** [algebra/arithmetic](../../algebra/arithmetic.md), [data/bool](../bool.md), [data/machine](../machine.md), [data/option](../option.md), [data/ordering](../ordering.md), [data/result](../result.md), [data/time/date](date.md), [data/time/date-time](date-time.md), [data/time/duration](duration.md), [data/time/time-of-day](time-of-day.md), [data/time/unit](unit.md), [data/wide](../wide.md), [relation/eq](../../relation/eq.md), [relation/ord](../../relation/ord.md).

<details class="doc-notes"><summary>Module notes</summary>

Data.Time.Span: a calendar-aware duration that keeps each unit.

A `Span` is TC39 Temporal's Duration as rendered by Jiff's `Span`:
ten unit values (years, months, weeks, days, hours, minutes, seconds,
milliseconds, microseconds, nanoseconds) that all share one sign.
"1 month 2 days" stays one month and two days: how long that is
depends on the date it is added to, which is why a `Span` is not a
`Duration` (Data.Time.Duration, an exact count of nanoseconds).

Representation. One sign (-1, 0, 1) and ten non-negative `I64`
magnitudes behind a private constructor (Jiff's layout,
design/datetime.md section 4). As held today (verified against the
emitted LLVM): one heap object of eleven unboxed `I64` words, read
at offsets 0, 8, .. 80; the class index is not stored in it.
Every magnitude is within its unit's limit (Jiff's limits, chosen so
any single unit spans at most the supported date range):

    years         19998          hours         175307616
    months        239976         minutes       10518456960
    weeks         1043497        seconds       631107417600
    days          7304484        milliseconds  631107417600000
                                 microseconds  631107417600000000
                                 nanoseconds   9223372036854775807

so the clock units of any span total fewer than 1.3e21 nanoseconds,
and days and weeks read as 24-hour days add fewer than 1.3e21 more:
every sum formed here is below 2^72 and lives in an `I128` with room
to spare. That bound is the overflow argument for every `wrapping-`
`I128` operation in this module; the few places where a caller's
unbounded value enters (a `Duration`, a rounding increment times a
unit) use a checked operation or a prior range test and say so.

The index (design/datetime.md T6). `Span (c :: SpanClass)` says
whether the span may hold calendar units. `Span Clock` holds hours
and smaller only: its length is a fixed number of nanoseconds, so it
can be compared, totalled, rounded and converted to a `Duration` with
no anchor, and those operations take `Span Clock` and cannot be
handed anything else. `Span Calendar` may hold days and larger; the
`-relative` forms take any class and an anchor (`Relative`). The
setters for hours and smaller preserve the class; the setters for
days and larger answer `Span Calendar` (even when the value set is
zero: the index is an upper bound, not a census). `span-to-clock` is
the checked way down and `span-to-calendar` the free way up.

A day is a calendar unit here, as in Jiff: Temporal lets a civil
Duration treat days as 24 hours with no anchor, and that convention
is available only under a name that says so
(`span-to-duration-civil-days`).

Design law shape.
  - All non-zero units share the span's sign. `span-negate` flips it,
    `span-abs` clears it; each accessor returns its unit with the
    sign applied, so `span-with-<unit> (span-<unit> s) s` is `Some s`.
  - `span-fieldwise-eq` is the ONLY equality: unit by unit. There is
    deliberately NO `Eq` instance. 2 hours and 120 minutes are
    different spans that have the same length, and 1 month and 30
    days are different spans whose lengths agree only sometimes; an
    `==` would have to pick one reading silently. Ask for
    `span-fieldwise-eq` (same fields) or `span-compare` /
    `span-compare-relative` (same length) by name.
  - `span-balance` changes only how a length is spelled: the result
    has the same length (the same `span-total` in every unit, the
    same `span-compare` class) with every unit above `largest` zero
    and every unit below it within its natural bound (minutes below
    60 and so on). Balancing is not rounding (T8): it never changes
    the length.
  - `span-round` is Temporal's Duration.prototype.round: round the
    length to a multiple of `increment` of `smallest` under `mode`,
    then balance up to `largest`. With a calendar `smallest` (week,
    month, year) the two candidates are the anchor plus the span's
    value truncated to the increment and that plus one increment
    (NudgeToCalendarUnit), and a result that fills a larger unit is
    carried up (BubbleRelativeDuration). When that window does not
    hold the point the span reaches, the two candidates are taken
    one increment further (ComputeNudgeWindow's additionalShift):
    from 2024-01-31T12:00, 1 year 28 days 23 hours reaches
    2025-03-01T11:00, past the anchor plus 1 year 1 month
    (2025-02-28T12:00, the day constrained), so the candidates are
    1 year 1 month and 1 year 2 months and `Ceil` answers the
    latter. A rounding up therefore never lands before the point
    and a rounding down never after it.
  - `span-total unit` is the exact length in `unit` as a reduced
    rational `(numerator, denominator)` with a positive denominator.
    For a calendar unit it is the whole units plus the fraction of
    the next one, measured on the anchor's own calendar (24 hours is
    1/30 of a month from 1 June and 1/31 from 1 July), in the same
    window the rounding uses (the span above is 13 + 23/744 months).
  - `span-compare` orders spans by length; anchored, by where they
    land from the anchor.
  - The anchored forms are all one construction, Temporal's: add the
    span to the anchor (`span-add-to-datetime`), then take the
    difference from the anchor to that point in the units asked for
    (`span-difference-civil`). Adding applies years and months first
    with the day constrained to the target month's length
    (2024-05-31 + 1 month = 2024-06-30), then weeks and days, then
    the clock units with a 24-hour civil day. The difference is
    DifferenceISODateTime: the largest whole count of each unit, from
    the largest down, that does not pass the end point, the day of
    the month being compared unconstrained (2024-05-31 until
    2024-09-30 is 3 months 30 days).

The zoned seam. `Relative` has two constructors, a civil `Date` (read
at midnight) and a civil `DateTime`. Every anchored operation reaches
the anchor through two private functions only: `origin-of` (the
anchor's civil reading) and `line` (a civil reading's position on a
nanosecond line; for civil anchors every day is 24 hours). A zoned
anchor (Data.Time.Zoned.Arithmetic, lane F) needs a third
constructor, `line` through the zone's civil-to-instant mapping, and
Temporal's NudgeToZonedTime beside `nudge-day-time`; nothing else in
the engine assumes a 24-hour day. Lane F did not take that road (it
would make this module import the zone modules): the zoned anchor
(`span-round-zoned` and its family) is in
Data.Time.Zoned.Arithmetic, built on this module's exports
(`span-difference-civil`, `span-difference-nanos`, `span-time-nanos`,
`span-from-units`) and on the four readers of `SpanRound`
(`span-round-largest`, `span-round-smallest`, `span-round-increment`,
`span-round-mode`) exported for it.

No operation faults (T2): refined arguments (`span-of-hours 2`),
`Option` for the setters and simple conversions, and
`Result SpanError` wherever more than one refusal is possible.

NAMED REFUSALS:
  - `Unit`: the unit type is `TimeUnit` (see Data.Time.Unit).
  - an `Eq` instance: refused on purpose (see the law shape).
  - an erased index: the index costs nothing in the object, but a
    function polymorphic in it (`forall (c :: SpanClass).`) receives
    the index as a run-time word argument, and a caller at a known
    class builds and drops a `Clock` or `Calendar` constructor value
    to pass it (seen in the emitted LLVM for `span-negate`). Nothing
    here reads it. Kept, because the index is what the spec asks
    for; it becomes free when the compiler erases unread indices.
  - an index variable without its binder: `Span c -> I64` alone is
    refused ("unknown name c in index position"), so every signature
    polymorphic in the class spells `forall (c :: SpanClass).`.
  - arithmetic in the index: the class of a sum or of a rounded span
    is not computed. The clock-only forms answer `Span Clock`; every
    anchored form answers `Span Calendar` whatever units the result
    has, and `span-to-clock` recovers the stronger index by a test.
  - a refined rational or a float as the total: `span-total` returns
    a pair of `I128` (refinements inside tuples only check for
    literals, and a wide scalar has no solver sort), reduced, with a
    positive denominator. `span-total-f64` divides the two.
  - `span-to-duration-days-24h`: that spelling does not lex (a hyphen
    followed by a digit); the function is
    `span-to-duration-civil-days`.
  - a days-are-24-hours anchor (Jiff's `SpanRelativeTo::
    days_are_24_hours`): not offered; anchor at any civil date
    instead (a civil day is always 24 hours).
  - Temporal's refusal of Duration.round with neither unit given: not
    ported. `span-round-default` rounds to nanoseconds, which only
    rebalances up to the span's own largest unit.
  - the 0.5.1 reference polyfill as the last word on calendar
    rounding: the current specification text (read 2026-11-17) moves
    a year or month rounding window one increment on when it does
    not hold the destination, and that is followed here (`settled`),
    as it is in Data.Time.Zoned.Arithmetic. That polyfill measures
    in the first window regardless (progress above 1), so in that
    one corner (a month or year window whose end had its day
    constrained, and a destination less than a day past it) its
    answers differ from these.
  - rounding at the very end of the range: the further candidate of
    the window is always read, shifted or not, and when it lies
    outside the range the answer is `SpanOutOfRange` even if the
    mode would not have chosen it.
  - text: no printer or parser lives here (Text.Time.Duration).

</details>

<details class="doc-synopsis"><summary>Synopsis (77 declarations)</summary>
<ul class="doc-synopsis-list"><li><a class="syn-name" href="#t-Class">Class</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Class</strong></code></li><li><a class="syn-name" href="#t-Error">Error</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code></li><li><a class="syn-name" href="#t-Relative">Relative</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Relative</strong></code></li><li><a class="syn-name" href="#t-Round">Round</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Round</strong></code></li><li><a class="syn-name" href="#t-Span">Span</a><code class="syn-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Span</strong> (<span class="tok-variable">c</span>: <span class="tok-constructor">Class</span>)</code></li><li><a class="syn-name" href="#v-abs">abs</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">abs</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span></code></li><li><a class="syn-name" href="#v-add-to-date">add-to-date</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">add-to-date</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a></code></li><li><a class="syn-name" href="#v-add-to-datetime">add-to-datetime</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">add-to-datetime</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a></code></li><li><a class="syn-name" href="#v-balance">balance</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">balance</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-balance-relative">balance-relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">balance-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-checked-add">checked-add</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">checked-add</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-checked-add-relative">checked-add-relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">checked-add-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-checked-sub">checked-sub</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">checked-sub</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-checked-sub-relative">checked-sub-relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">checked-sub-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-clock-from-units">clock-from-units</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">clock-from-units</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-compare">compare</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">compare</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code></li><li><a class="syn-name" href="#v-compare-relative">compare-relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">compare-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code></li><li><a class="syn-name" href="#v-days">days</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">days</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-difference-civil">difference-civil</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">difference-civil</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-RoundMode" title="data/time/unit.RoundMode">RoundMode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-difference-nanos">difference-nanos</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">difference-nanos</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-RoundMode" title="data/time/unit.RoundMode">RoundMode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-fieldwise-eq">fieldwise-eq</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">fieldwise-eq</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-from-duration">from-duration</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-duration</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-from-units">from-units</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">from-units</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-hours">hours</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">hours</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-is-clock">is-clock</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-clock</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-is-negative">is-negative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-negative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-is-positive">is-positive</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-positive</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-is-zero">is-zero</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">is-zero</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code></li><li><a class="syn-name" href="#v-largest-unit">largest-unit</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">largest-unit</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a></code></li><li><a class="syn-name" href="#v-microseconds">microseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">microseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-milliseconds">milliseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">milliseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-minutes">minutes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">minutes</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-months">months</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">months</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-nanoseconds">nanoseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">nanoseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-negate">negate</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">negate</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span></code></li><li><a class="syn-name" href="#v-of-days">of-days</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-days</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -7304484) 7304484) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code></li><li><a class="syn-name" href="#v-of-hours">of-hours</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-hours</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -175307616) 175307616) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li><li><a class="syn-name" href="#v-of-microseconds">of-microseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-microseconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -631107417600000000) 631107417600000000) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li><li><a class="syn-name" href="#v-of-milliseconds">of-milliseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-milliseconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -631107417600000) 631107417600000) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li><li><a class="syn-name" href="#v-of-minutes">of-minutes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-minutes</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -10518456960) 10518456960) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li><li><a class="syn-name" href="#v-of-months">of-months</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-months</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -239976) 239976) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code></li><li><a class="syn-name" href="#v-of-nanoseconds">of-nanoseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-nanoseconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -9223372036854775807) 9223372036854775807) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li><li><a class="syn-name" href="#v-of-seconds">of-seconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-seconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -631107417600) 631107417600) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li><li><a class="syn-name" href="#v-of-weeks">of-weeks</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-weeks</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -1043497) 1043497) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code></li><li><a class="syn-name" href="#v-of-years">of-years</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">of-years</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -19998) 19998) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code></li><li><a class="syn-name" href="#v-round">round</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">round</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-round-default">round-default</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">round-default</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a></code></li><li><a class="syn-name" href="#v-round-increment">round-increment</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">round-increment</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-round-largest">round-largest</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">round-largest</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a></code></li><li><a class="syn-name" href="#v-round-mode">round-mode</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">round-mode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-RoundMode" title="data/time/unit.RoundMode">RoundMode</a></code></li><li><a class="syn-name" href="#v-round-smallest">round-smallest</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">round-smallest</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a></code></li><li><a class="syn-name" href="#v-seconds">seconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">seconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-sign">sign</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">sign</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -1) 1) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-span-round-relative">span-round-relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">span-round-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-time-nanos">time-nanos</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">time-nanos</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a></code></li><li><a class="syn-name" href="#v-to-calendar">to-calendar</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-calendar</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code></li><li><a class="syn-name" href="#v-to-clock">to-clock</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-clock</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code></li><li><a class="syn-name" href="#v-to-duration">to-duration</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-duration</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a></code></li><li><a class="syn-name" href="#v-to-duration-checked">to-duration-checked</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-duration-checked</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a></code></li><li><a class="syn-name" href="#v-to-duration-civil-days">to-duration-civil-days</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">to-duration-civil-days</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a></code></li><li><a class="syn-name" href="#v-total">total</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">total</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>)</code></li><li><a class="syn-name" href="#v-total-f64">total-f64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">total-f64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F64">F64</a></code></li><li><a class="syn-name" href="#v-total-relative">total-relative</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">total-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>)</code></li><li><a class="syn-name" href="#v-total-relative-f64">total-relative-f64</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">total-relative-f64</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F64">F64</a></code></li><li><a class="syn-name" href="#v-weeks">weeks</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">weeks</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-with-days">with-days</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-days</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-with-hours">with-hours</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-hours</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code></li><li><a class="syn-name" href="#v-with-microseconds">with-microseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-microseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code></li><li><a class="syn-name" href="#v-with-milliseconds">with-milliseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-milliseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code></li><li><a class="syn-name" href="#v-with-minutes">with-minutes</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-minutes</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code></li><li><a class="syn-name" href="#v-with-months">with-months</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-months</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-with-nanoseconds">with-nanoseconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-nanoseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code></li><li><a class="syn-name" href="#v-with-seconds">with-seconds</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-seconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code></li><li><a class="syn-name" href="#v-with-weeks">with-weeks</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-weeks</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-with-years">with-years</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">with-years</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code></li><li><a class="syn-name" href="#v-years">years</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">years</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code></li><li><a class="syn-name" href="#v-zero">zero</a><code class="syn-sig"><strong class="doc-decl-name tok-variable">zero</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code></li></ul>
</details>

# Types

<article class="doc-entry" id="t-Class">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Class</strong></code><span class="doc-sig-links"><a href="#t-Class" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L227" title="View source at line 227">Source</a></span></div>
<div class="doc-body">

Whether a span may hold calendar units (day and larger).

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Clock"><code><strong class="tok-constructor">Clock</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Class" title="data/time/span.Class">Class</a></code></li><li id="k-Calendar"><code><strong class="tok-constructor">Calendar</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Class" title="data/time/span.Class">Class</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Error">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Error</strong></code><span class="doc-sig-links"><a href="#t-Error" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L237" title="View source at line 237">Source</a></span></div>
<div class="doc-body">

The refusals of this module and of Data.Time.Arithmetic.

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-SignConflict"><code><strong class="tok-constructor">SignConflict</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a></code><div class="doc-child-prose">Units of both signs were given.</div></li><li id="k-UnitLimit"><code><strong class="tok-constructor">UnitLimit</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a></code><div class="doc-child-prose">A unit's magnitude is beyond its limit (header table).</div></li><li id="k-NeedsAnchor"><code><strong class="tok-constructor">NeedsAnchor</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a></code><div class="doc-child-prose">A calendar unit (day or larger), in the span or asked for, where there is no anchor to give it a length.</div></li><li id="k-BadUnits"><code><strong class="tok-constructor">BadUnits</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a></code><div class="doc-child-prose">largest is smaller than smallest, or a unit the operation does not accept.</div></li><li id="k-BadIncrement"><code><strong class="tok-constructor">BadIncrement</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a></code><div class="doc-child-prose">The rounding increment is not valid for the smallest unit.</div></li><li id="k-OutOfRange"><code><strong class="tok-constructor">OutOfRange</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a></code><div class="doc-child-prose">A date, date-time or timestamp left the supported range.</div></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Relative">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Relative</strong></code><span class="doc-sig-links"><a href="#t-Relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1156" title="View source at line 1156">Source</a></span></div>
<div class="doc-body">

What a span with calendar units is measured from. A `Date` is read
at midnight. (The zoned anchor is lane F's; the header describes
the seam.)

<div class="doc-children"><h4>Constructors</h4><ul><li id="k-Date"><code><strong class="tok-constructor">Date</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a></code></li><li id="k-DateTime"><code><strong class="tok-constructor">DateTime</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a></code></li></ul></div>
</div>
</article>

<article class="doc-entry" id="t-Round">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Round</strong></code><span class="doc-sig-links"><a href="#t-Round" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1198" title="View source at line 1198">Source</a></span></div>
<div class="doc-body">

The options of `span-round` (T7): the largest unit of the result
(unset means the larger of the span's own largest unit and
`smallest`), the smallest unit, the increment and the mode.

<details class="doc-instances"><summary>Instances (2)</summary><ul><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#c-LargestOption" title="data/time/unit.LargestOption">LargestOption</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/time/span/#instances">data/time/span</a></span></li><li><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#c-RoundingOptions" title="data/time/unit.RoundingOptions">RoundingOptions</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a></code> <span class="doc-inst-meta">implicit · <a href="/packages/stdlib/data/time/span/#instances">data/time/span</a></span></li></ul></details>
</div>
</article>

<article class="doc-entry" id="t-Span">
<div class="doc-sig-bar"><code class="doc-sig"><span class="tok-keyword">data</span> <strong class="doc-decl-name tok-constructor">Span</strong> (<span class="tok-variable">c</span>: <span class="tok-constructor">Class</span>)</code><span class="doc-sig-links"><a href="#t-Span" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L233" title="View source at line 233">Source</a></span></div>
<div class="doc-body">

The sign (-1, 0, 1), then the ten magnitudes from years down to
nanoseconds (header). Not exported: the sign and limit invariants.

</div>
</article>

# Values

<article class="doc-entry" id="v-abs">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">abs</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span></code><span class="doc-sig-links"><a href="#v-abs" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L580" title="View source at line 580">Source</a></span></div>
</article>

<article class="doc-entry" id="v-add-to-date">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">add-to-date</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date/#t-Date" title="data/time/date.Date">Date</a></code><span class="doc-sig-links"><a href="#v-add-to-date" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L762" title="View source at line 762">Source</a></span></div>
<div class="doc-body">

Temporal's PlainDate.prototype.add: the clock units are balanced
into whole 24-hour days, truncated toward zero, and join the days
(ToDateDurationRecordWithoutTime); the remainder below a day is
dropped. `None` when the date leaves the range.

</div>
</article>

<article class="doc-entry" id="v-add-to-datetime">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">add-to-datetime</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a></code><span class="doc-sig-links"><a href="#v-add-to-datetime" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L787" title="View source at line 787">Source</a></span></div>
</article>

<article class="doc-entry" id="v-balance">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">balance</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-balance" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1174" title="View source at line 1174">Source</a></span></div>
<div class="doc-body">

Respell a clock span with units up to `largest` (`Hour` or
smaller): 90 minutes to `Hour` is 1 hour 30 minutes, and back to
`Minute` is 90 minutes.
  Err SpanNeedsAnchor  `largest` is a calendar unit
  Err SpanUnitLimit    a unit of the result passes its limit

</div>
</article>

<article class="doc-entry" id="v-balance-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">balance-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-balance-relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1184" title="View source at line 1184">Source</a></span></div>
<div class="doc-body">

Respell any span with units up to `largest`, measured from the
anchor: 2756 hours from 2020-01-01 to `Year` is 3 months 23 days
20 hours.
  Err SpanOutOfRange  the anchor plus the span leaves the range
  Err SpanUnitLimit   a unit of the result passes its limit

</div>
</article>

<article class="doc-entry" id="v-checked-add">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">checked-add</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-checked-add" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1404" title="View source at line 1404">Source</a></span></div>
<div class="doc-body">

The sum of two clock spans, spelled up to the larger of their
largest units (Temporal's AddDurations). `None` when a unit of the
result passes its limit.

</div>
</article>

<article class="doc-entry" id="v-checked-add-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">checked-add-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-checked-add-relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1419" title="View source at line 1419">Source</a></span></div>
<div class="doc-body">

The sum of any two spans measured from the anchor (Jiff's
`Span::checked_add` with a relative date-time): the anchor moves by
`a`, then by `b`, and the result is the difference from the anchor
to that point, spelled up to the larger of the two spans' largest
units.
  Err SpanOutOfRange  a step leaves the range
  Err SpanUnitLimit   a unit of the result passes its limit

</div>
</article>

<article class="doc-entry" id="v-checked-sub">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">checked-sub</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-checked-sub" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1409" title="View source at line 1409">Source</a></span></div>
</article>

<article class="doc-entry" id="v-checked-sub-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">checked-sub-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-checked-sub-relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1429" title="View source at line 1429">Source</a></span></div>
</article>

<article class="doc-entry" id="v-clock-from-units">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">clock-from-units</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-clock-from-units" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L454" title="View source at line 454">Source</a></span></div>
<div class="doc-body">

The six clock units at once, from hours down to nanoseconds.

</div>
</article>

<article class="doc-entry" id="v-compare">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">compare</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code><span class="doc-sig-links"><a href="#v-compare" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1363" title="View source at line 1363">Source</a></span></div>
<div class="doc-body">

Clock spans by length: 2 hours and 120 minutes are `EQ`.

</div>
</article>

<article class="doc-entry" id="v-compare-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">compare-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/ordering/#t-Ordering" title="data/ordering.Ordering">Ordering</a></code><span class="doc-sig-links"><a href="#v-compare-relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1386" title="View source at line 1386">Source</a></span></div>
<div class="doc-body">

Any two spans by length, measured from the anchor (Temporal's
Duration.compare with a plain relativeTo: the date parts are turned
into days from the anchor's date, and a civil day is 24 hours).
One month and 30 days are `EQ` from 1 June and differ from 1 July.
  Err SpanOutOfRange  the anchor plus a span's date part leaves the
                      range

</div>
</article>

<article class="doc-entry" id="v-days">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">days</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-days" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L539" title="View source at line 539">Source</a></span></div>
</article>

<article class="doc-entry" id="v-difference-civil">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">difference-civil</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-RoundMode" title="data/time/unit.RoundMode">RoundMode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/date-time/#t-DateTime" title="data/time/date-time.DateTime">DateTime</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-difference-civil" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1120" title="View source at line 1120">Source</a></span></div>
<div class="doc-body">

The engine behind every civil `until`/`since` and every anchored
span operation: the span from `a` to `b` with units up to
`largest`, rounded to `inc` of `smallest` under `mode` relative to
`a` (Temporal's DifferencePlainDateTimeWithRounding and
TemporalDurationFromInternal). Data.Time.Arithmetic gives it its
everyday names and defaults.
  Err SpanBadUnits      `largest` is smaller than `smallest`
  Err SpanBadIncrement  `inc` is not valid for `smallest`
                        (`unit-span-increment-ok`)
  Err SpanOutOfRange    a rounding candidate lies outside the
                        date range
  Err SpanUnitLimit     a unit of the result passes its limit

</div>
</article>

<article class="doc-entry" id="v-difference-nanos">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">difference-nanos</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-RoundMode" title="data/time/unit.RoundMode">RoundMode</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-difference-nanos" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1139" title="View source at line 1139">Source</a></span></div>
<div class="doc-body">

The engine for differences that are a plain nanosecond count (two
times of day, two timestamps) and for clock-only spans: round
`nanos` to `inc` of `smallest` under `mode` (RoundTimeDuration),
then spell it in units up to `largest`. Both units must be `Hour`
or smaller.
  Err SpanBadUnits      a calendar unit, or `largest` smaller than
                        `smallest`
  Err SpanBadIncrement  `inc` is not valid for `smallest`
  Err SpanUnitLimit     the count is `I128`'s minimum, the rounded
                        value leaves `I128`, or a unit of the
                        result passes its limit

</div>
</article>

<article class="doc-entry" id="v-fieldwise-eq">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">fieldwise-eq</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">a</span> <span class="tok-variable">b</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">a</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">b</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-fieldwise-eq" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L585" title="View source at line 585">Source</a></span></div>
<div class="doc-body">

Unit by unit, and the sign. The only equality (header).

</div>
</article>

<article class="doc-entry" id="v-from-duration">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-duration</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-from-duration" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L704" title="View source at line 704">Source</a></span></div>
<div class="doc-body">

A `Duration` spelled in units up to `largest`, which must be `Hour`
or smaller (a duration has no days: `None` for a calendar unit).
`None` also when a unit would pass its limit (a duration can be far
longer than any span).

</div>
</article>

<article class="doc-entry" id="v-from-units">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">from-units</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-from-units" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L450" title="View source at line 450">Source</a></span></div>
<div class="doc-body">

All ten units at once, signed, from years down to nanoseconds.
`Err SpanUnitLimit` when a unit is beyond its limit,
`Err SpanSignConflict` when two units have opposite signs.

</div>
</article>

<article class="doc-entry" id="v-hours">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">hours</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-hours" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L542" title="View source at line 542">Source</a></span></div>
</article>

<article class="doc-entry" id="v-is-clock">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-clock</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-clock" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L608" title="View source at line 608">Source</a></span></div>
<div class="doc-body">

Whether every calendar unit (days and larger) is zero.

</div>
</article>

<article class="doc-entry" id="v-is-negative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-negative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-negative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L569" title="View source at line 569">Source</a></span></div>
</article>

<article class="doc-entry" id="v-is-positive">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-positive</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-positive" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L572" title="View source at line 572">Source</a></span></div>
</article>

<article class="doc-entry" id="v-is-zero">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">is-zero</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/bool/" title="Bool">Bool</a></code><span class="doc-sig-links"><a href="#v-is-zero" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L566" title="View source at line 566">Source</a></span></div>
</article>

<article class="doc-entry" id="v-largest-unit">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">largest-unit</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a></code><span class="doc-sig-links"><a href="#v-largest-unit" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L594" title="View source at line 594">Source</a></span></div>
<div class="doc-body">

The largest non-zero unit; `Nanosecond` for the zero span
(Temporal's DefaultTemporalLargestUnit).

</div>
</article>

<article class="doc-entry" id="v-microseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">microseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-microseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L554" title="View source at line 554">Source</a></span></div>
</article>

<article class="doc-entry" id="v-milliseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">milliseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-milliseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L551" title="View source at line 551">Source</a></span></div>
</article>

<article class="doc-entry" id="v-minutes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">minutes</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-minutes" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L545" title="View source at line 545">Source</a></span></div>
</article>

<article class="doc-entry" id="v-months">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">months</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-months" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L533" title="View source at line 533">Source</a></span></div>
</article>

<article class="doc-entry" id="v-nanoseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">nanoseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-nanoseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L557" title="View source at line 557">Source</a></span></div>
</article>

<article class="doc-entry" id="v-negate">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">negate</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span></code><span class="doc-sig-links"><a href="#v-negate" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L576" title="View source at line 576">Source</a></span></div>
<div class="doc-body">

Total: only the sign changes.

</div>
</article>

<article class="doc-entry" id="v-of-days">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-days</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -7304484) 7304484) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code><span class="doc-sig-links"><a href="#v-of-days" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L469" title="View source at line 469">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-hours">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-hours</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -175307616) 175307616) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-of-hours" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L472" title="View source at line 472">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-microseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-microseconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -631107417600000000) 631107417600000000) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-of-microseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L484" title="View source at line 484">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-milliseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-milliseconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -631107417600000) 631107417600000) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-of-milliseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L481" title="View source at line 481">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-minutes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-minutes</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -10518456960) 10518456960) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-of-minutes" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L475" title="View source at line 475">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-months">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-months</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -239976) 239976) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code><span class="doc-sig-links"><a href="#v-of-months" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L463" title="View source at line 463">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-nanoseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-nanoseconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -9223372036854775807) 9223372036854775807) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-of-nanoseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L487" title="View source at line 487">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-seconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-seconds</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -631107417600) 631107417600) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-of-seconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L478" title="View source at line 478">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-weeks">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-weeks</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -1043497) 1043497) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code><span class="doc-sig-links"><a href="#v-of-weeks" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L466" title="View source at line 466">Source</a></span></div>
</article>

<article class="doc-entry" id="v-of-years">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">of-years</strong>: (<span class="tok-variable">n</span>: ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -19998) 19998) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a>) <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code><span class="doc-sig-links"><a href="#v-of-years" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L460" title="View source at line 460">Source</a></span></div>
<div class="doc-body">

One unit, total: the limit is in the argument's type, so
`span-of-hours 2` checks with nothing else written and a literal
beyond the limit is refused at compile time.

</div>
</article>

<article class="doc-entry" id="v-round">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">round</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-round" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1259" title="View source at line 1259">Source</a></span></div>
<div class="doc-body">

Round a clock span: 2 hours 30 minutes to `Hour` is 3 hours under
`HalfExpand` and 2 under `Trunc`.
  Err SpanNeedsAnchor   a calendar unit is asked for
  Err SpanBadUnits      `largest` is smaller than `smallest`
  Err SpanBadIncrement  the increment is not valid for `smallest`
  Err SpanUnitLimit     a unit of the result passes its limit

</div>
</article>

<article class="doc-entry" id="v-round-default">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">round-default</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a></code><span class="doc-sig-links"><a href="#v-round-default" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1203" title="View source at line 1203">Source</a></span></div>
<div class="doc-body">

Largest unset, smallest `Nanosecond`, increment 1, `HalfExpand`
(Temporal's defaults for Duration.prototype.round).

</div>
</article>

<article class="doc-entry" id="v-round-increment">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">round-increment</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-round-increment" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1245" title="View source at line 1245">Source</a></span></div>
</article>

<article class="doc-entry" id="v-round-largest">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">round-largest</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a></code><span class="doc-sig-links"><a href="#v-round-largest" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1238" title="View source at line 1238">Source</a></span></div>
<div class="doc-body">

The validated settings of a `SpanRound` for a given span, for an
engine outside this module (Data.Time.Zoned.Arithmetic, whose
anchor is a `Zoned`): the resolved largest unit or the refusal
(as `span-round` would answer it), and the three plain knobs.

</div>
</article>

<article class="doc-entry" id="v-round-mode">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">round-mode</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-RoundMode" title="data/time/unit.RoundMode">RoundMode</a></code><span class="doc-sig-links"><a href="#v-round-mode" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1249" title="View source at line 1249">Source</a></span></div>
</article>

<article class="doc-entry" id="v-round-smallest">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">round-smallest</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a></code><span class="doc-sig-links"><a href="#v-round-smallest" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1241" title="View source at line 1241">Source</a></span></div>
</article>

<article class="doc-entry" id="v-seconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">seconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-seconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L548" title="View source at line 548">Source</a></span></div>
</article>

<article class="doc-entry" id="v-sign">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">sign</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> ((<a class="doc-type-link tok-constructor" href="/packages/stdlib/algebra/arithmetic/#t-InRange" title="algebra/arithmetic.InRange">InRange</a> -1) 1) <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-sign" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L561" title="View source at line 561">Source</a></span></div>
<div class="doc-body">

-1, 0 or 1.

</div>
</article>

<article class="doc-entry" id="v-span-round-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">span-round-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-span-round-relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1273" title="View source at line 1273">Source</a></span></div>
<div class="doc-body">

Round any span, measured from the anchor: 1 month 1 day 1 hour
from 2022-01-01 with largest and smallest `Day` is 32 days.
  Err SpanBadUnits, SpanBadIncrement  as above
  Err SpanOutOfRange  the anchor plus the span, or a rounding
                      candidate, leaves the range
  Err SpanUnitLimit   a unit of the result passes its limit

</div>
</article>

<article class="doc-entry" id="v-time-nanos">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">time-nanos</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a></code><span class="doc-sig-links"><a href="#v-time-nanos" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L623" title="View source at line 623">Source</a></span></div>
<div class="doc-body">

The clock units (hours and smaller) as one signed nanosecond count;
the calendar units are not part of it. Below 1.3e21 in magnitude
(header), so the wrapping sums are exact.

</div>
</article>

<article class="doc-entry" id="v-to-calendar">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-calendar</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span></code><span class="doc-sig-links"><a href="#v-to-calendar" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L617" title="View source at line 617">Source</a></span></div>
<div class="doc-body">

The free way up.

</div>
</article>

<article class="doc-entry" id="v-to-clock">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-clock</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span>)</code><span class="doc-sig-links"><a href="#v-to-clock" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L613" title="View source at line 613">Source</a></span></div>
<div class="doc-body">

The checked way down the index: `None` when a calendar unit is
non-zero.

</div>
</article>

<article class="doc-entry" id="v-to-duration">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-duration</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a></code><span class="doc-sig-links"><a href="#v-to-duration" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L712" title="View source at line 712">Source</a></span></div>
<div class="doc-body">

Total on the clock class: the exact length. (The count is below
1.3e21, inside `Duration`'s range, so the `None` arm is
unreachable.)

</div>
</article>

<article class="doc-entry" id="v-to-duration-checked">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-duration-checked</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a></code><span class="doc-sig-links"><a href="#v-to-duration-checked" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L719" title="View source at line 719">Source</a></span></div>
<div class="doc-body">

The same for any class, by a test: `None` when a calendar unit
(days or larger) is non-zero, since its length depends on a date.

</div>
</article>

<article class="doc-entry" id="v-to-duration-civil-days">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">to-duration-civil-days</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/duration/#t-Duration" title="data/time/duration.Duration">Duration</a></code><span class="doc-sig-links"><a href="#v-to-duration-civil-days" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L727" title="View source at line 727">Source</a></span></div>
<div class="doc-body">

The named convention "a day is 24 hours" (and so a week is 168):
exact for civil time, wrong across a zone transition, which is why
it has to be asked for by name. Years and months have no fixed
length under any convention: `None`.

</div>
</article>

<article class="doc-entry" id="v-total">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">total</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>)</code><span class="doc-sig-links"><a href="#v-total" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1300" title="View source at line 1300">Source</a></span></div>
<div class="doc-body">

The exact length of a clock span in `unit` (`Hour` or smaller), as
a reduced fraction: 90 minutes in hours is (3, 2).
  Err SpanNeedsAnchor  `unit` is a calendar unit

</div>
</article>

<article class="doc-entry" id="v-total-f64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">total-f64</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F64">F64</a></code><span class="doc-sig-links"><a href="#v-total-f64" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1349" title="View source at line 1349">Source</a></span></div>
<div class="doc-body">

The totals as the nearest `F64` to the exact fraction's two halves
divided (what Temporal and Jiff return).

</div>
</article>

<article class="doc-entry" id="v-total-relative">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">total-relative</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>, <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/wide/" title="I128">I128</a>)</code><span class="doc-sig-links"><a href="#v-total-relative" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1312" title="View source at line 1312">Source</a></span></div>
<div class="doc-body">

The exact length of any span in `unit`, measured from the anchor
(Temporal's Duration.prototype.total with a plain relativeTo). For
week, month and year: the whole units, plus the fraction of the
next one that the remainder covers on the anchor's calendar
(NudgeToCalendarUnit's total, increment 1).
  Err SpanOutOfRange  the anchor plus the span, or the end of the
                      unit being measured, leaves the range

</div>
</article>

<article class="doc-entry" id="v-total-relative-f64">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">total-relative-f64</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#t-TimeUnit" title="data/time/unit.TimeUnit">TimeUnit</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Relative" title="data/time/span.Relative">Relative</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/result/#t-Result" title="data/core.Result">Result</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Error" title="data/time/span.Error">Error</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="F64">F64</a></code><span class="doc-sig-links"><a href="#v-total-relative-f64" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L1352" title="View source at line 1352">Source</a></span></div>
</article>

<article class="doc-entry" id="v-weeks">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">weeks</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-weeks" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L536" title="View source at line 536">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-days">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-days</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-with-days" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L504" title="View source at line 504">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-hours">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-hours</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code><span class="doc-sig-links"><a href="#v-with-hours" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L507" title="View source at line 507">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-microseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-microseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code><span class="doc-sig-links"><a href="#v-with-microseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L519" title="View source at line 519">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-milliseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-milliseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code><span class="doc-sig-links"><a href="#v-with-milliseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L516" title="View source at line 516">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-minutes">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-minutes</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code><span class="doc-sig-links"><a href="#v-with-minutes" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L510" title="View source at line 510">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-months">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-months</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-with-months" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L498" title="View source at line 498">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-nanoseconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-nanoseconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code><span class="doc-sig-links"><a href="#v-with-nanoseconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L522" title="View source at line 522">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-seconds">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-seconds</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span>)</code><span class="doc-sig-links"><a href="#v-with-seconds" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L513" title="View source at line 513">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-weeks">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-weeks</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-with-weeks" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L501" title="View source at line 501">Source</a></span></div>
</article>

<article class="doc-entry" id="v-with-years">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">with-years</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/option/#t-Option" title="data/core.Option">Option</a> (<a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Calendar</span>)</code><span class="doc-sig-links"><a href="#v-with-years" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L495" title="View source at line 495">Source</a></span></div>
<div class="doc-body">

Set one unit to a signed value, keeping the others. `None` when the
value is beyond the unit's limit or its sign conflicts with another
non-zero unit. Setting a unit to zero always succeeds. The four
calendar setters answer `Span Calendar`; the six clock setters keep
the class.

</div>
</article>

<article class="doc-entry" id="v-years">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">years</strong>: <span class="tok-keyword">forall</span> <span class="tok-variable">c</span>. <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-variable">c</span> <span class="tok-operator">-&gt;</span> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/machine/" title="I64">I64</a></code><span class="doc-sig-links"><a href="#v-years" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L530" title="View source at line 530">Source</a></span></div>
<div class="doc-body">

Each unit with the span's sign applied.

</div>
</article>

<article class="doc-entry" id="v-zero">
<div class="doc-sig-bar"><code class="doc-sig"><strong class="doc-decl-name tok-variable">zero</strong>: <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Span" title="data/time/span.Span">Span</a> <span class="tok-constructor">Clock</span></code><span class="doc-sig-links"><a href="#v-zero" title="Permalink">#</a><a href="/packages/stdlib/data/time/span/source/#L444" title="View source at line 444">Source</a></span></div>
</article>

# Instances

Exported checked instances declared in this module. For law checking, see [rewrites and optimization](../../../reference/12-rewrites-and-optimization.md).

<ul class="doc-module-instances">
<li id="i-LargestOption_SpanRound"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#c-LargestOption" title="data/time/unit.LargestOption">LargestOption</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a></code> <span class="doc-inst-meta">Implicit · <code>data/time/span.LargestOption_SpanRound</code></span></li>
<li id="i-RoundingOptions_SpanRound"><code><a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/unit/#c-RoundingOptions" title="data/time/unit.RoundingOptions">RoundingOptions</a> <a class="doc-type-link tok-constructor" href="/packages/stdlib/data/time/span/#t-Round" title="data/time/span.Round">Round</a></code> <span class="doc-inst-meta">Implicit · <code>data/time/span.RoundingOptions_SpanRound</code></span></li>
</ul>
