# Choosing the first test in an ordered match

[CT-211](https://github.com/iand675/cinch/issues/279) changes the self-hosted
decision tree builder. The Rust seed keeps its existing lowering. For example,
when matching a nested tag and a machine integer with many distinct literals,
a single switch can dismiss most inputs before examining the nested value.

## What can move

Expand products as before. Consider only non-wild patterns in the first
remaining row. The subjects have already been evaluated. Inspecting a tag
or a machine word is pure. A nested occurrence becomes available only on a
path that establishes the enclosing constructor. Choosing among available
tests leaves each specialized row list in source order. A wildcard reaches
every applicable arm, and a failed guard resumes with the remaining rows.
Neither guard evaluation nor alias binding moves into the scoring pass.
DAG interning, cleanup and the existing node budget are unchanged.

The old heuristic maximized constrained rows, then preferred complete
coverage and finally fewer distinct keys. Keep this as the default. In the
focused cases it selects the nested argument first, as in source order.
The baseline is the actual prior compiler, which can choose other orders
on other programs. A column with no competitor needs no histogram.

The independent score in `cinch/runtime-ir/discriminant` counts rows by
head key. Let N be the row count, W the wildcards, K the distinct keys
and M the largest bucket. W + M bounds the rows left after any single
switch arm, including the default. A candidate must satisfy all of these
conditions.

* The emitter can form a multiway switch over immediate literals or boxed
  constructors. At least four rows constrain it and K is at least three.
* W + M is at most two thirds of N and strictly smaller than the default
  choice's estimate. Ties between challengers use the old preference.
* The extra wildcard copies fit within 2N. Charge W times K for an open
  domain and W times (K − 1) for exhaustive coverage.
* Keep a complete Boolean test when it already wins the old ranking.

These are compilation heuristics. They do not predict input frequencies.
A first experiment allowed the integer to displace a complete Boolean.
The worker grew from 473 to 709 bytes. Conditional branches per input held
at 1.77 while switches doubled from 0.5 to 1. The revised policy preserves
that predicate. The first experiment also limited wildcard copies to N,
which rejected a useful guarded case with both a common catch-all and an
earlier overlapping fallback. The revised bound admits that case. The
fanout regression still rejects eight keys with four replicated rows.

## Validation

The selective matrix fixture covers a large owned integer and as-pattern,
guard failure, a wildcard preceding a specific row, transposed columns and
excessive replication. Check both the result with RC diagnostics and the
first switch's exact key set. The generated differential test separately
interprets shape masks, literal collisions, wildcards and ordered guards.
Each batch contains twelve workers and covers all 512 combinations of
shape, key and guard bits, plus early termination and repeated periods.

The native benchmark imports an effectful read from an independent provider
after discarding its source. Its C driver aborts on an extra or out-of-order
read. The read itself signals termination. A four-lane loop checks that
signal before each remaining lane. Full traversal, empty inputs and stops
at 1–5, 7–8, 63–65 and 256–257 cover both complete and short final groups.
A separate oracle checks a wrapping, order-sensitive checksum and visit count.

Dynamic counts come from separate untimed clients. Add volatile counters
to the optimized worker, remove inferred memory restrictions, verify with
LLVM and disable further IR passes for code generation. Check results and
entry counts after 3, 65 and 65,536 visits. These are executed LLVM
operations. A switch may represent several native comparisons. Worker
symbol sizes exclude jump tables, callees and caller code.

## Results on Linux x86-64

Keep the bounded choice enabled. It matched the handwritten key-first
implementation's dynamic operation counts in all three sparse variants
(scalar, four-lane, high hit rate) without increasing heap traffic. It costs
code size and can lose when the key is usually present. The compiler has
no reliable hit-rate information here.

| Worker | Comparisons/input | Conditional branches/input | Switches/input | Worker bytes | Client text bytes |
|---|---:|---:|---:|---:|---:|
| Deep | 0.78 → 0.03 | 0 → 0 | 1.25 → 1.11 | 381 → 802 | 1490 → 1922 |
| Sparse | 0.53 → 0.06 | 0.50 → 0.03 | 1.50 → 1.08 | 420 → 641 | 1538 → 1762 |
| Sparse × 4 | 0.53 → 0.06 | 0.50 → 0.03 | 1.50 → 1.08 | 420 → 641 | 1650 → 1874 |
| Sparse, frequent hits | 0.72 → 0.47 | 0.50 → 0.25 | 1.50 → 1.62 | 420 → 641 | 1538 → 1762 |

The sparse worker also eliminated 0.04 loads/input (0.36 with frequent
hits). Fourteen of 128 keys have a row in the sparse workload, with one
to four shapes per key. Frequent hits use the same matcher and fourteen
of sixteen keys. Deep covers all shapes at every listed key.

The first timing rounds ran during compilation. To reduce scheduling
noise, retime the digest-checked binaries separately on CPU 4. Each size
uses two warmups and 41 pairs with random order within each pair. The
table gives median paired time changes. Negative values mean less time.
The 1M column includes the interquartile range. This is a shared host
and a periodic input distribution, so small differences merit caution.

| Case | 1,001 | 100,001 | 1,000,001 | 2,000,001 |
|---|---:|---:|---:|---:|
| Deep | +5.7% | −14.3% | −17.9% [−19.5, −9.5] | −10.6% |
| Sparse | −8.9% | −25.9% | −30.4% [−33.5, −25.3] | −24.5% |
| Sparse × 4 | −13.5% | −17.9% | −30.9% [−37.6, −20.0] | −29.5% |
| Sparse renamed | −7.5% | −22.4% | −23.2% [−30.5, −16.6] | −21.9% |
| Sparse, frequent hits | +5.4% | +3.2% | +4.2% [−0.3, +12.0] | +2.8% |

At 1,000,001 rows the scalar, four-lane and high-hit sparse clients took
3.97, 4.01 and 5.87 ns/input. Handwritten equivalents took 4.18, 4.01
and 6.25 ns/input. The other ten baseline/candidate pairs were byte
identical. All thirty executables had zero header allocations at 257 rows.
The earlier relinked trial of the revised policy and the fixed point
produced identical IR and binaries on all thirty builds. Two fresh client
builds per side for sparse, sparse4, direct and shared also agreed.

Compilation costs vary by client. In nine warm compiler-server samples
with the first rebuilt Stage 2, median process CPU to emit the selective
fixture fell from 252 to 220 ms while the guarded ownership fixture rose
from 194 to 222 ms. Other clients had different changes. The compiler
itself grew 4,592 bytes, and packed compiler IR grew 18,347 bytes against
the local stock stage. Bootstrap telemetry flagged higher CPU, peak RSS
and packed size against its historical reference. The parallel builds
used different job counts and cache states, so they cannot isolate a CPU
or RSS effect of this scoring rule.

## Reproduce

Use the prior compiler from 54beaf8ce as STOCK, a matching Stage 3 base
as BASE and the fixed-point compiler as NEW. Build in an isolated lane.
Set OUT to a fresh scratch directory. Keep both sides on the same base.

```sh
tooling/bootstrap.sh --seed-stage3 "$STOCK" -j 4 check
tooling/run-stage-targets.sh --stage 3 --out "$OUT/tests" decision_tree_patterns \
  pattern_matrix_guard_fallthrough pattern_matrix_shared_fallbacks \
  pattern_coverage_diagnostics pattern_field_names string_and_cons_patterns
python3 tooling/check_discriminant.py --stage "$BASE" --compiler "$STOCK"
python3 tooling/check_discriminant.py --stage "$BASE" --compiler "$NEW"
python3 tooling/bench_discriminant.py --stage "$BASE" --compiler "$NEW" \
  --baseline-compiler "$STOCK" --work "$OUT/pair" --require-fold \
  --counts 1001 100001 1000001 --builds 2 --samples 25 --shuffle-seed 213
python3 tooling/count_discriminant.py --stage "$BASE" --work "$OUT/pair"
taskset -c 4 python3 tooling/resample_discriminant.py "$OUT/pair" \
  --counts 100001 1000001 --samples 41 --seed 214
taskset -c 4 python3 tooling/resample_discriminant.py "$OUT/pair" \
  --counts 1001 2000001 --samples 41 --seed 217
python3 tooling/bench_cold_pair.py --stage "$BASE" --candidate "$NEW" \
  --out "$OUT/emit" --seed 215 --samples 9 --cases decision_tree_patterns/selective_matrix \
  decision_tree_patterns/guarded_matrix_owned_fallthrough decision_tree_patterns/nested_adt_eval \
  fold_loops/simulation string_fast/boundaries
```

The generated test checks ordered checksums rather than saving every arm
result. It supplements the per-case assertions in the integration fixture.
The counter pass only instruments the workers in these single-threaded
fixtures and must be kept separate from throughput measurement.

## Integration status at this checkpoint

The bootstrap converged after one extra hop. Stages 2 and 3 produced
the same executable. The interface check and changed-source probe passed.
All 28 decision-tree, guard and shared-fallback tests passed, plus five
coverage diagnostics and four string/list pattern tests. Two of six
field-name tests failed on both stock and candidate. The fixtures include
misindented top-level declarations. Correcting them exposed a separate
singleton overlap diagnostic on elimination of an empty type.

The broader stream fold preflight also found failures. The stock compiler
reproduced the buffered loop shape failures and the vector type error.
These are under investigation with the CT-212 stream work. No test
expectations or compiler switches were relaxed for the measurements.
