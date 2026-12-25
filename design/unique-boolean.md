# A single test for a family of predicates

[CT-203](https://github.com/iand675/cinch/issues/271) asks whether a
callback predicate can reduce to a test of the callback's identity.
For example, four predicates can return False, True, False and False
at a given input. Only the second identity matters. The inverse distribution
uses the same test with its two result literals swapped.

## Proof and representation

The rule runs when constructing a devirtualized call. It inherits the
existing pure-spine, closed target-set, flow convergence, target eligibility
and size checks. Every candidate must have a local monomorphic clause
with plain scalar parameters, pure arrows, a boolean result and exactly
the required number of arguments including captured values.

* A literal body cannot observe any of the inputs. The existing strict
  head and argument bindings stay outside the identity test, so even
  discarded arguments evaluate in the original order.
* A computed body needs a successful [CT-202 evaluation](constant-lookup.md).
  The evaluator requires a complete vector of literal arguments. In
  particular it declines a computed body with missing captured inputs.
  A constant on every normal return alone would permit skipping effects
  or divergence.
* Reject an open set, a missing proof, uniform results and any split with
  more than one candidate on each side. The ordinary cascade remains
  available, including CT-202 folding of individual arms. A three-way
  split with two true results has a unique false result and is valid.
* The existing guard compares function identity if the names are distinct.
  Otherwise it includes the number of captured arguments. No result relies
  on the order in which the analysis enumerates targets.

When closures become an unboxed enumeration, web planning needs to see
all possible alternatives. For a test with opposite literal outcomes
the planner maps the default literal to every remaining target. After
constructor assignment the generated case tests the exceptional
constructor and uses a wildcard for all others. This retains the existing
tag representation and avoids carrying a function pointer just to perform
the comparison. A function-only test can recover a unique closure shape
only if exactly one candidate matches, including for families with three
or more filled counts of the same function.

## Reproduction

The `unique_boolean` target calls every member of a four-function family
at three inputs. It checks both singleton polarities and a two-versus-two
split, then repeats the experiment after renaming and a provider body
edit. The observable predicates and the provider-supplied predicate
must retain their effects and dynamic behavior. The Core probe in
`bootstrap_uniform_return` checks the ordering of a strict IO argument
before the test for both polarities.

```sh
taskset -c 4 python3 -B tooling/bench_boolean_dispatch.py \
  --baseline "$CT202_STAGE" --stage build/bootstrap/stage3 \
  --builds 3 --samples 15 --shuffle-seed 203 \
  --counts 100001 1000001 5000000 --require-fold
```

The benchmark distinguishes comparisons inside the worker from the cost
of mapping a source choice to an internal tag in the caller. Renaming
can change the mapping even if it leaves the predicate result unchanged.

## Stage 3 measurements

Linux x86-64, Clang 20.1.8 at O2, CT-202 (`e1b00fdf7`) versus CT-203
(compiler through `88db2d160`). Run the command above with
`--work build/predicate-paired`, then repeat with
`tooling/bench_boxed_predicate.py --work build/boxed-paired` and the
same options. For the second round use separate output directories,
five builds, 41 samples and seed 1203. Each build starts in a fresh
directory. Each sample checks a rolling checksum and effect count.
Additional runs at 0, 1, 2 and 257 check allocation counters and leaks.

The boxed test uses the same selector in a one-off probe with a partial
application. Its result seeds the checksum. This keeps the closure ABI
live while leaving the hot worker's family closed. The emitted worker
uses pointer guards on the entry stubs.

| Worker | Raw checks before → after | Direct predicate calls before → after | Module IR bytes before → after | Object text bytes both |
| --- | ---: | ---: | ---: | ---: |
| Unique tag | 4 → 1 | 4 → 0 | 56064 → 54875 | 1106 |
| Renamed tag | 4 → 1 | 4 → 0 | 56064 → 54875 | 1090 |
| Computed tag | 4 → 1 | 0 → 0 | 55269 → 54875 | 1106 |
| Split tag | 4 → 4 | 4 → 4 | 56064 → 56064 | 1090 |
| Unique pointer | 3 → 1 | 4 → 0 | 60922 → 59661 | 1682 |
| Inverse pointer | 3 → 1 | 4 → 0 | 60922 → 59726 | 1682 |
| Computed pointer | 3 → 1 | 0 → 0 | 60032 → 59154 | 1682 |
| Split pointer | 3 → 3 | 4 → 4 | 60922 → 60922 | 1698 |

LLVM already reached one comparison for each positive case. All eight
unboxed object and executable pairs were byte-identical in both rounds.
In the boxed case the order of emitted stubs changed. The linked unique
worker in both builds loaded the entry address once and used a compare
and conditional move to select between the two additions. The loop
still called the selector and dropped the closure.

At five million callbacks the unboxed unique medians were 1.443 → 1.460
and 1.891 → 1.978 ns. The effect control measured 20.016 → 19.002 and
22.087 → 21.732 ns. Even identical executables produced differences at
this scale. The median of clean build medians across the eight cases was
5484 → 4989 ms and 4522 → 4351 ms. This includes frontend and link time.

For the boxed unique case the same measurements gave 4.985 → 4.954 and
5.977 → 5.941 ns, versus 5.225 → 5.212 and 6.049 → 5.894 ns for the
unchanged split control. Median build times across the four boxed cases
were 4781 → 4935 and 4572 → 4381 ms. Allocation counters matched for
every pair in both rounds. All leak checks passed.

Keep the one-test representation for the smaller IR and the explicit
proof available before LLVM. These measurements establish neither a
runtime nor a build-time gain. The 16-byte difference between the
unique and renamed loops motivates measuring selector layout separately.

## Choosing private constructor tags

The single predicate comparison leaves a second question. If a caller
chooses a function from an integer, a lexical ordering of worker names
can require a translation from that integer to an internal tag. Permuting
the tags can remove the translation. A second call site may prefer a
different permutation.

The web scan records a hint for equality chains on the same local against
0, 1, … with distinct, uncaptured function values and a final default.
Equality uses the same machine-operation decoder as partial evaluation.
A different rank for the same name permanently invalidates that rank.
Only components of three to twelve uncaptured members with exactly one
member at each rank use the hint. Both planning passes start with the
same deterministic order and use the same validated permutation.

This changes only private constructor numbering. The original conditions
still run, including for negative and out-of-range values. The last arm
remains the default. No extra target enters a component. An incorrect
cost prediction can miss an optimization but cannot authorize a new
call or make a case exhaustive. The Core test covers repeats, both
orders of disagreement, gaps, duplicate functions, captures and tests
of different locals.

Run `tooling/bench_selector_order.py` with the same two protocols as above,
using the CT-203 compiler before the layout change as baseline. The
three- and five-target masks deliberately produce values above the last
explicit key. A competing control reverses the order at a second site.

| Family | Loop table references before → after | Table bytes before → after | Object text bytes before → after |
| --- | ---: | ---: | ---: |
| 3 | 0 → 0 | 0 → 0 | 1138 → 1138 |
| 4 | 1 → 0 | 32 → 0 | 1106 → 1090 |
| 5 inverse | 1 → 0 | 32 → 0 | 1122 → 1122 |
| 8 | 1 → 0 | 64 → 0 | 1138 → 1106 |
| Sparse | 0 → 0 | 0 → 0 | 1170 → 1170 |
| Competing | 2 → 2 | 64 → 64 | 1186 → 1186 |

Table bytes count the i64 entries in optimized LLVM IR. Text bytes
exclude the read-only tables. At O2 the four- and eight-target loops
pass the masked integer directly. Five targets use an unsigned minimum
with four. Three retain two selects. The hand-written scalar cases have
1090 bytes of text and no tables.

| Family | First round ns/callback | Repeat ns/callback |
| --- | ---: | ---: |
| 3 | 1.765 → 1.814 | 1.793 → 1.832 |
| 4 | 1.548 → 1.502 | 1.524 → 1.553 |
| 5 inverse | 1.771 → 1.476 | 1.797 → 1.505 |
| 8 | 1.538 → 1.648 | 1.540 → 1.516 |
| Sparse | 2.128 → 2.151 | 2.137 → 2.104 |
| Competing | 1.981 → 1.781 | 1.847 → 1.794 |

These are five-million-callback medians. The median of build medians
was 5148 → 5226 ms and then 5052 → 4977 ms. All assembly hashes
reproduced across rounds. The sparse, competing and four manual controls
also had identical binaries across compilers. Allocation checks matched
and all checksums and leak checks passed.

A third run reused the repeat binaries for 3 and 5 targets and both
matching manual controls. Each round shuffled all eight binaries with
seed 2203. At 10,000,001 calls with two warmups and 101 samples the
three-target medians were 2.057 → 2.014 ns and the five-target medians
were 2.030 → 1.718 ns. The manual five-target control moved from 1.770
to 1.666 ns. On this host the five-target case consistently saved about
0.3 ns per call. Its linked loop replaces a bounds branch and indexed
load with a compare and conditional move. For other widths the timings
do not establish a stable speed change. The layout rule is justified
by the table and code size reductions as well as that specific gain.
