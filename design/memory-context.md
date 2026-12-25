# Allocation lifetimes at direct calls

[CT-209](https://github.com/iand675/cinch/issues/277) asks whether to treat
two uses of one allocating function differently. **Keep the profiler and
specializer opt-in.** The hot consumer of a four-word record gets much faster
when the producer returns just two words. Static analysis makes the same
decision without training. We found no eligible local calls in the compiler
itself and no evidence yet for charging all builds for this analysis.

## Reproduction

Use an existing self-hosted Stage 3 and matching Rust bootstrap rlib as in
[worker sharing](worker-sharing.md). The experiment uses Stage 3 release IR,
Clang 20.1.8 at -O2 and the ordinary runtime. There is no seed lowering or
bootstrap change. Each run builds the provider once, discards its source and
opens a new client session on the compiled layer. Each measured client build
emits IR, saves the input, applies the selected policy, compiles and links.
The fresh run includes opening and closing a new compiler for each build.
Both exclude provider preparation, training execution and checking.

```sh
PYTHONPATH=tooling python3 -m unittest test_memory_context
python3 tooling/audit_memory_context.py
python3 tooling/bench_memory_context.py --work build/memory-confirm \
  --builds 3 --samples 15 --counts 100001 1000001 --shuffle-seed 209
python3 tooling/check_memory_replay.py --work build/memory-confirm
python3 tooling/bench_memory_context.py --work build/memory-fresh --fresh-client \
  --builds 3 --samples 31 --counts 100001 2000001 --shuffle-seed 210
```

Each work directory contains report.json with individual times, medians,
median absolute deviations, hashes and allocation traces. Each case retains
original.ll, bench.ll, optimized.ll, bench.asm and the linked executable.
To inspect one training run from the repository root, use

```sh
w=build/memory-confirm
t=$w/candidate-shared.train
python3 tooling/memory_context.py report "$t/original.ll" \
  --provider "$w/candidate-provider/layer.cpk" --provider "$w/candidate-provider/provider.o" \
  --profile "$t/training.profile"
```

For another Stage 3 client use `instrument -o train.ll` with the original
IR and provider options, compile the generated train.c alongside train.ll,
and run with CINCH_MEMORY_PROFILE set to a writable file. Use `use -o out.ll`
on the original IR with the same provider options and --profile pointing to
that file. Use `static -o out.ll` to skip counters and thresholds. Only
instrument one client module per executable. All training builds here count
with relaxed atomics. Files are written once at normal shutdown, outside
the timed loop. The standalone LLVM [MemProf comparison](memory-llvm.md)
explains why interposing on the system allocator misses these objects.

## What qualifies

The existing constructed product result plan in runtime-ir/array handles
up to three fields for an ordinary uniform constructor. Packet has four.
Its producer and callers are deliberately noinline. The local path reads
the first and third fields. The escaping path hands the object to a separately
built Vault constructor and later recovers a different pair. An order-sensitive
checksum covers all results. The manual control computes the hot sum directly.

* Accept canonical unoptimized Stage 3 text only. Identify a straight-line
  factory by its body. The result must be one fresh constructor with every
  word initialized exactly once. Shape is tag + 256 times the pointer mask.
  Reject descriptor 255 and any nonzero mask. Removing the drop of this object
  can release no children. Keep all prefix calls in order, even those producing
  discarded fields. This assumes ordinary allocation semantics, excluding
  observation of allocator counters, resource exhaustion or an object's address.
* Follow casts and bounded offsets to loads in the caller, then require a
  single matching release in the same block. Compare all uses of the returned
  word and derived pointers against a whole-function census. An escape, a
  second release, a use in a successor or an unexplained use fails the proof.
  Preserve unrelated calls. Share workers by producer and distinct demanded
  offsets, returning one or two words. Keep the original boxed entry for
  every other use, including indirect calls.
* Count direct successful returns and only their **proven** terminal drops.
  A zero in the unknown column says nothing about when that object dies.
  No sample supplies ownership facts. The guided policy requires at least
  256 observations and one eighth of that factory's observed direct calls.
  Static uses the same safety test without the frequency thresholds.
  Both decisions ignore source names. The bounded reader validates the
  ordered site list, unsigned counts and exact drop totals. Identity binds
  the full IR and each supplied provider artifact in order. Missing, stale
  or malformed feedback leaves the input unchanged.
* Training for 65,536 iterations measured 64,512 local results and 1,024
  unknown results for the shared factory. Inverting the branch makes the
  local context too rare. Adding a second local consumer gives it 512 hits,
  with 512 more on the escaping path. The static policy specializes both
  local consumers. Feedback leaves the uncommon one boxed.

The replay test reverses the provider's recovery operands. Both the layer
and object changed while the client remained byte-identical. Replacing
either artifact invalidated feedback, as did a renamed client. The rebuilt
fallback passed seven counts. Across 24 builds, nine additional counts per
build passed with RC debugging, including both sides of 64 and 128.
The harness checks exact header blocks, bytes, frees, live counts and
checksums. All 24 inputs to Clang also passed LLVM verification.

## Machine code and reach

In optimized IR the shared hot call changes from i64 holding an address to
a fastcc pair of i64. In the linked x86-64 executable, the stock hot path
calls factory, reads offsets 16 and 0, and calls the leaf release. The new
worker uses mov and lea for n and 3n. Its caller adds RDX to RAX. The cold
path retains the calls to factory, stash, recover.lent and the object release.
The instrumented client uses locked increments. The static and guided shared
IR match byte for byte.

The audit verifies every module against modules.json. The 403 Stage 3
compiler modules contain 81,767 textual constructor calls. Of 72 functions
matching this factory grammar, the 67 matching direct calls across all
callers including wrappers immediately return the result. None supplies
a local projection. This census excludes indirect and noncanonical calls.
It cannot estimate the benefit of interprocedural propagation, owned fields
or optimizing a wider application corpus. A native extension should first
demonstrate demand across those boundaries and compare against static
projection before adding a profile format to the compiler.

## Measurements

Linux x86-64 on a shared EPYC 9V74 host. Runs were pinned to one logical
CPU each. The 5-sample pilot at 100,001 iterations gave 11.20 ns per step
stock and 3.43 guided. After adding provider identity checks, the 15-sample
repeat at 1,000,001 gave 15.16 stock, 15.98 instrumented, 4.14 guided and
4.06 static. At 100,001 it gave 15.78, 16.47, 4.15 and 4.14. Reused-session
build medians pooled across the six cases and three builds were 1030,
1261, 1150 and 1226 ms, respectively. Compilation overlapped other work
on separate CPUs. Small differences are unreliable.

To isolate collection cost, add `--profile-cost` to the replay command.
After two warmups, 101 randomly ordered pairs of 300,001 iterations gave
median paired overhead of 4.46% for shared (middle half 0.30–6.82%),
2.55% for renamed, 0.25% for inverted and 6.23% for double. A second 101-pair run gave 2.54%, 4.65%, 0.58% and
6.47% respectively. These are
counter costs. Deployment with feedback also needs an instrumented build,
training, file output and a second compilation.

At 257 steps shared and renamed fell from 269 to 16 allocations, saving
10,120 bytes each and matching manual. Inverted retained 1,016 allocations
guided and used 1,012 static. Double went from 263 to 10 guided or 8 static.
Unknown retained all 522. Every check ended at zero live blocks.

### Fresh client results

Median ± median absolute deviation in ns per step for 31 samples of
2,000,001 steps. Client object text bytes follow the four timing columns
in order and exclude the separately compiled profile writer.

| Case | Stock | Instrumented | Guided | Static | Text bytes |
|---|---:|---:|---:|---:|---:|
| shared | 10.09 ± 0.58 | 10.64 ± 0.88 | 3.68 ± 0.16 | 3.80 ± 0.31 | 1474 / 1506 / 1400 / 1400 |
| renamed | 10.40 ± 0.72 | 10.59 ± 0.78 | 3.69 ± 0.18 | 3.65 ± 0.23 | 1474 / 1506 / 1400 / 1400 |
| inverted | 42.49 ± 2.49 | 43.00 ± 2.67 | 41.26 ± 2.53 | 41.53 ± 2.48 | 1474 / 1506 / 1474 / 1400 |
| double | 10.73 ± 0.32 | 11.06 ± 0.50 | 3.63 ± 0.36 | 3.43 ± 0.21 | 1554 / 1618 / 1560 / 1480 |
| unknown | 34.34 ± 2.19 | 34.20 ± 3.01 | 34.44 ± 1.85 | 33.82 ± 1.49 | 1586 / 1586 / 1586 / 1586 |
| manual | 2.55 ± 0.23 | 2.65 ± 0.18 | 2.53 ± 0.14 | 2.55 ± 0.19 | 1378 / 1378 / 1378 / 1378 |

Fresh build medians across 18 client builds per mode were 3927, 3919,
3950 and 3924 ms. Shared alone took 4038, 3964, 3966 and 4044 ms.
At 100,001 steps shared measured 9.76, 10.18, 3.19 and 3.41 ns.
The speedup is clear within each round. Absolute throughput varies
across runs, and even byte-identical code produced different medians.
There is no measurable runtime advantage here for paying the extra
training cost. On double, the frequency cutoff also adds 80 text bytes
relative to static by keeping a second boxed consumer.
