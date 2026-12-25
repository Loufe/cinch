# Closed indirect calls and LLVM target lists

[CT-204](https://github.com/iand675/cinch/issues/272) concerns the
[LLVM callees contract](https://llvm.org/docs/LangRef.html#callees-metadata).
Omitting a possible target introduces undefined behavior. A literal list of
the source-level callbacks can therefore be dangerous even for a closed set.

In native code a call can pass through several layers.

* The caller invokes a direct apply helper with a closure. The helper loads
  its entry pointer. Another call to the same helper can receive a different
  closure, including a value supplied by an independently built module.
* Each local entry stub passes a literal worker address to an internal
  helper shared by workers with the same calling convention. This helper
  calls its target indirectly at saturation. Its possible targets include
  **all** the worker addresses passed to this helper. The entry stubs
  themselves have a different signature.
* In the CT-203 effect workload, four predicate workers share the latter
  helper with two lambdas from the entry point. Listing only the four
  workers would be incorrect. The open closure call must also stay open.

LLVM 20 can already propagate the target set from the actual callers of an
internal helper. Running this on the completed compilation unit avoids having
to carry a second proof through worker discovery, caching and sharding.
Increasing the tracking limit lets the pass represent larger sets. Exceeding
the limit must discard the fact entirely.

## Threshold sweep

Use the saved Stage 3 benchmark directories from [CT-203](unique-boolean.md).
This isolates backend compile time from frontend emission and linking.

```sh
python3 -B tooling/sweep_callees.py build/predicate-paired build/boxed-paired \
  --rounds 5 --thresholds 4 8 16 32 --out build/sweep1.json
python3 -B tooling/sweep_callees.py build/boxed-paired build/predicate-paired \
  --rounds 7 --thresholds 32 16 8 7 6 5 --out build/sweep2.json
```

On Linux x86-64 with Clang 20.1.8 at O2, the six-target metadata appeared
at exactly six. The default, four and five all omitted it. The smaller
two-worker sets already had metadata by default. All 12 workloads produced
byte-identical objects at every threshold across both sweeps (888 compiles).
This includes the effectful and four boxed cases where metadata changed.
Consequently the existing linked runtime results apply to the same code.
Across the 12 workload medians, default versus limit 32 took 71.56 versus
69.23 ms and then 70.64 versus 71.42 ms. The timing difference reversed.
There is no evidence here for raising the limit globally.

## Residual indirect calls

`tooling/bench_callees.py` compares the default backend to two ways of
increasing coverage. The Clang experiment changes just the tracking limit.
The opt experiment runs called-value propagation before O2 with a
verify-only invocation as control. Both use a fresh compiler process
for each client. The harness requires identical emitted client IR in each
pair and reconstructs the worker sets independently from the entry stubs.

```sh
for mode in opt clang; do
  taskset -c 1 python3 -B tooling/bench_callees.py --stage "$CT203_STAGE" \
    --compare "$mode" --work "build/callees-$mode" --builds 1 --samples 7 \
    --counts 100001 1000001
done
taskset -c 4 python3 -B tooling/bench_callees.py --stage "$CT203_STAGE" \
  --compare clang --work build/callees-repeat --builds 3 --samples 15 \
  --shuffle-seed 1204 --counts 100001 1000001 5000000
```

All 14 helper sites across the seven programs received exact lists with
the explicit opt pass. The generic closure entry stayed unrestricted.
Clang at O2 already annotated the smaller indirect worker sets or made
singleton calls direct. The higher limit added one annotation each for
the 13-target family, its renamed equivalent and the 16-target family.
The opaque case mixes a local function and a callback obtained through
a separately built provider. The client sees only the provider package
and object. Editing the provider multiplier changed its object and the
expected output with identical client source and IR. The local helper's
singleton set cannot describe the external entry point.

The repeat used CT-203 Stage 3 on Linux x86-64 with Clang 20.1.8.
Times below are medians, with provider builds included for both opaque
cases. The callback count was five million. Shared host load varied.

| Workload | Text bytes both | Build ms default → 32 | ns per callback default → 32 |
| --- | ---: | ---: | ---: |
| 13 targets | 2530 | 3159 → 3318 | 16.267 → 18.231 |
| Renamed | 2530 | 3170 → 3799 | 17.375 → 16.817 |
| 16 targets | 2754 | 3484 → 3481 | 30.209 → 32.864 |
| Opaque | 1762 | 9737 → 10544 | 31.798 → 25.615 |
| Provider edit | 1762 | 9157 → 10176 | 26.997 → 25.707 |
| One effectful worker | 1602 | 3768 → 4373 | 11.905 → 15.005 |
| Two effectful workers | 1778 | 3520 → 3724 | 22.595 → 25.521 |

Both comparisons and the repeat matched disassembly, allocation counters
and text size for all seven pairs. The repeat also matched complete object
and executable hashes in every pair. Runtime differences therefore cannot
be attributed to code generation. Checksums, effect counts and leak checks
passed. Retain the default LLVM pipeline. Revisit if a downstream pass
starts using these larger sets to transform calls, or when evaluating a
different link-time optimization pipeline.
