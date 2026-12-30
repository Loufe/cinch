# Reachability and imported specialization measurements

Compared GitHub main `548a73bd0` with `23c81df50` on an AMD EPYC 9V74
Linux VM with five visible CPUs and four CPUs of quota. The [raw samples](reachability-samples.json)
include artifact hashes. See the [audit and protocol](README.md) for what
changed and the limits on specialization.

## Reproduction

Use the same Stage 3 seed for two separate `--no-pgo` bootstrap checks.
Set `BASE` and `NEW` to the resulting stage3 directories. From the
candidate checkout with Clang and LLVM 20.1.8 and Rust 1.100.0, run

```sh
measure() {
    output="$1"
    shift
    python3 tooling/bench_dictionaries.py "$BASE" "$NEW" "$output" \
        --discard-executables --runs 21 --builds 7 --count 8000000 "$@"
}
measure rebuilt --cases atomic1 atomic2 atomic4 --window returned --rebuild-atomic
measure imported --cases atomic1 atomic2 atomic4 --window discarded
measure local --cases recursive nested chain mutual cycle
```

* **Rebuilt** uses separate copies of the atomic provider compiled from
  standard-library source by the respective compiler. Both produced identical
  object and interface hashes. The one-off builds took 21.48 and 19.32 seconds.
  They are excluded from the client timings. Each worker sums returned tickets
  locally. The generic version also has a typeclass for converting each ticket
  to I64. Both the combined sum and final counter must match.
* **Imported** uses the ordinary prebuilt `effect/concurrent/atomic` import
  and discards the old value. This changes two variables relative to rebuilt.
  Compare compilers within a row. Both groups measure 8 million relaxed
  increments per worker on one shared I64. The suffix is the worker count.
  One common timer measures from last arrival to last completion, including
  scheduling within the window. No CPU affinity was set.
* **Local** measures 8 million recurrence steps including process startup and
  teardown. All versions check the result. Mono denotes handwritten concrete
  Cinch in each experiment.

Builds ran sequentially in shuffled blocks of four, with fresh client
directories on tmpfs and warm filesystem caches. Clean includes release IR,
Clang -O2 and linking. Edit measures a changed failure return code through
IR emission in a freshly warmed developer session. Text counts executable
sections of the client object. Executable size includes the provider and
runtime. Sizes are from the last build. Each runtime block shuffles all
variants, with one warmup block excluded. No bootstrap, tests or other
benchmark groups ran alongside these trials.

## Validation

Both N−1 bootstraps reached a Stage 2/3 fixed point and passed the smoke,
interface and changed-source checks. The compiler executable shrank from
35,687,648 to 35,672,984 bytes. Its `.text` grew by 864 bytes to 20,431,950.
Both builds warned about CPU and memory relative to the repository telemetry
reference. Stage 3 recorded 3,050.9 and 3,206.9 CPU seconds, with 2.39 and
2.44 GiB peak RSS respectively. Build concurrency differed (two versus four
jobs) and other validation overlapped. These are diagnostics only.

All 18 focused Stage 3 tests passed across dictionary specialization, atomic
lowering, concurrency primitives, mutation wire and region rank-2 tests.
A mutation swapping acquire and sequentially consistent load destinations
failed the order assertion even though the program still returned 42.
The unused-caller regression failed on the baseline. The imported queue
regression caught a leak in an intermediate compiler when a partially
applied recursive call was fused into a back edge. Its final version passes
with leak checking.

The Rust seed debug library run passed 855 of 856 tests. The unchanged
50,000-row join produced the correct count but exceeded its two-second
budget at 7.64 seconds. Three isolated reruns passed and another took
2.91 seconds. The threshold is unchanged.

## What changed in the loop

For rebuilt providers, generic throughput improved in all three worker
regimes. The baseline already used a direct borrowed call. For instance,
`llvm-objdump -dr bench.o` shows the one-worker generic loop calling
`bench/atomic.AtomicNum_I64.fetch-add.lent` within a 27-byte back edge.
The candidate eliminates the provider call. The loop now contains eight
unrolled `lock xadd` instructions and no calls. The one-worker generic and
concrete loops occupy 112 and 113 bytes respectively. In the two- and
four-worker clients every such loop is 113 bytes and byte-identical across
generic and concrete variants, measured from the branch target through the
backward branch. This does not imply identical whole clients or timings.

Generic client text grew by 192–384 bytes. The four-worker median clean
build increased from 14.87 to 19.06 seconds. Paired build intervals are
wide, including both gains and losses. At four workers both Rust and C++
had higher median throughput than generic Cinch.

Cross-compiling the candidate's one-worker generic IR with
`clang -target aarch64-linux-gnu -O2 -S` selected an `ldxr`/`stxr`
retry loop with `-march=armv8-a` and `ldadd` with `-march=armv8.1-a+lse`.
This checks instruction selection only. Runtime trials used x86-64.

## Candidate and handwritten controls

Rates are millions of operations per second. Intervals use the paired
method described below. An interval crossing zero leaves the direction
uncertain. It cannot establish equivalence.

| Case | Generic | Handwritten | Rust | C++ | Generic vs handwritten |
| --- | ---: | ---: | ---: | ---: | ---: |
| rebuilt 1 | 209.67 | 223.75 | 232.79 | 196.88 | -5.5% [-13.2, +26.5] |
| rebuilt 2 | 115.95 | 86.00 | 113.30 | 103.43 | +10.0% [-14.2, +55.1] |
| rebuilt 4 | 100.66 | 114.01 | 115.34 | 124.51 | -14.8% [-17.4, +13.3] |

## Medians and sizes

Each cell shows baseline → candidate.

| Case | Client | Mops/s | Clean ms | Edit ms | Client text B | Executable B |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| rebuilt 1 | generic | 101.21 → 209.67 | 16,733.4 → 14,548.5 | 234.5 → 205.6 | 978 → 1,362 | 43,875,712 → 43,875,760 |
| rebuilt 1 | mono | 104.87 → 223.75 | 16,624.5 → 17,270.2 | 177.7 → 191.2 | 978 → 1,234 | 43,875,712 → 43,875,712 |
| rebuilt 2 | generic | 62.32 → 115.95 | 18,408.8 → 18,472.2 | 259.2 → 408.3 | 2,594 → 2,786 | 43,880,320 → 43,880,344 |
| rebuilt 2 | mono | 68.83 → 86.00 | 17,490.3 → 17,440.0 | 281.3 → 202.8 | 2,594 → 2,754 | 43,880,320 → 43,880,320 |
| rebuilt 4 | generic | 64.07 → 100.66 | 14,872.2 → 19,057.2 | 202.0 → 253.0 | 3,026 → 3,410 | 43,880,592 → 43,880,616 |
| rebuilt 4 | mono | 68.79 → 114.01 | 14,221.7 → 17,112.4 | 179.4 → 240.7 | 3,026 → 3,378 | 43,880,592 → 43,880,592 |

## Paired changes

Each cell gives the median percentage change by round, followed by its
two-sided sign-test interval. Positive means higher throughput or slower
compilation. The median of ratios can differ from the ratio of medians.
For timing builds the range covers all seven pairs. For runtime it spans
the sixth through sixteenth ordered changes among 21 pairs. Under independent
sampling the nominal coverage is 98.4% and 97.3% respectively. VM load can
correlate trials. No correction for multiple comparisons was applied.

| Case | Client | Throughput | Clean time | Edit time |
| --- | --- | ---: | ---: | ---: |
| rebuilt 1 | generic | +100.8% [+78.8, +168.1] | -6.9% [-22.9, +60.9] | -29.8% [-85.7, +77.8] |
| rebuilt 1 | mono | +91.2% [+61.9, +131.8] | +15.5% [-13.6, +39.8] | +24.6% [-89.4, +51.2] |
| rebuilt 2 | generic | +128.2% [+71.3, +184.8] | +7.9% [-31.3, +46.0] | +27.7% [-91.5, +572.2] |
| rebuilt 2 | mono | +58.1% [+38.0, +92.5] | +5.0% [-38.0, +35.3] | -21.4% [-74.4, +141.2] |
| rebuilt 4 | generic | +57.2% [+44.3, +86.7] | +25.1% [-11.3, +54.4] | +26.2% [-56.8, +571.0] |
| rebuilt 4 | mono | +80.0% [+40.9, +105.7] | +9.1% [-5.1, +49.4] | +26.8% [-44.6, +189.6] |
