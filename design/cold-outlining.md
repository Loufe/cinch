# Cold outlining in Stage 3

[CT-210](https://github.com/iand675/cinch/issues/278) tests moving a large
fallback out of a small worker. Keep the lowering unchanged by default.
The cost of a cold helper depends on where the machine branch lands, how
much code already lies off the fast path, and how often the fallback runs.
A smaller worker symbol alone is poor evidence of a faster loop.

## The decision

[Survey and pass ordering](cold-survey.md) covers existing cold hints and a
verifier failure on a required tail call in the compiler. We therefore
separate three decisions.

1. Does a profile change code generation by itself? Collect LLVM IR edge
   counts before Clang optimization and replay them against the exact
   module, object, layer, driver and tool versions. Bind the merged profile
   by digest. Missing or stale input returns the ordinary build. The harness
   rejects a missed replay when comparing policies.
2. Can LLVM split the fallback? Try its ordinary -O2 pipeline with
   hot-cold splitting enabled, both with and without feedback. Also try
   a 1/32 probability threshold, six arguments and cold section placement.
   Neither setting extracted the large branch from these noinline workers.
   LLVM still changed code elsewhere. As a separate late alternative, use
   LLVM's x86 machine function splitter, setting its global threshold at
   2,048 executions (1/32 of 65,536 training steps). This makes a fragment
   of the same machine function and introduces no new calling convention.
   The absolute cutoff only makes sense for the calibrated training run.
3. What if the compiler returns the cold result directly? In
   `tooling/cold_outline.py` recognize a verified Stage 3 diamond with
   two single-block arms, one merge and a single returned i64 phi.
   The chosen branch needs at least eight value calls, at least 1,024
   total observations at the branch, and at most 1/32 of the traffic.
   Move the complete arm into a cold noinline helper, preserving the
   original function attributes and requesting unwind tables on both.
   Pass only live word parameters in their original order. Limit these
   to six under the tested x86-64 ABI, with a wide control allowing 16.

The last policy uses canonical pre-optimization Stage 3 IR printed by
LLVM 20. It is an opt-in tool, restricted to this producer. It does not
accept arbitrary LLVM modules. The single entry and exit, SSA dominance
and immediate return exclude extra live outputs. Every use in the moved
instructions must be defined there or passed through the word signature.
Only ordinary word calls, RC operations, word loads and their address
calculations can move. Reject unsupported instructions such as musttail,
stack access via alloca, exceptional edges and operand bundles. Keep
the call and release sequence, including dynamic dispatch through the
apply stub. No closure target or ownership fact comes from the profile.
Profiles influence cost only. Neither arm changes the condition or
executes speculatively. The experiment assumes normal Cinch calls without
observable caller frame identity. It makes no claim about arbitrary FFI
stack inspection, nonlocal returns or cross-platform exception handling.

## Cases and checks

The Stage 3 provider is built once, then its source disappears. The client
branches on the low six bits of a runtime input. A cheap add competes
with 16 dependent opaque calls whose distinct salts affect an ordered
checksum. The renamed worker must produce the same result. The unknown
variant gets an opaque closure from the provider. Its multiplier differs
from the direct function and it must still be invoked and released.
Inverted calls the large arm 63 times in 64. Pressure passes nine live
words, including three stack arguments. The scalar policy declines both
inverted and pressure, and wide accepts pressure.

Rebuilding the provider with a separate scaling function changed its
layer and object but left the client byte-identical. Substituting either
artifact independently rejected replay. Nine RC-debug runs checked
boundary counts on the new fallback. Every timed variant separately
checks output and runs leak/allocator checks at 0, 1, 2 and 257 steps.
The scalar policies must match the PGO control's allocator traces.

In the shared case, optimized LLVM reduces the extracted edge to a call
returning one i64. The linked x86-64 code uses a conditional jump to the
separate helper with the argument already in RDI. The ordinary worker was
221 bytes. It is now 18 bytes plus 207 cold bytes. The fast path remains
five instructions, but the jump grows from short to near, taking that
path from 14 to 18 bytes. No extra stack accesses, spills, reloads or
calls appear. The same holds for renamed. Unknown goes from 295 to
18 + 278 bytes. Wide pressure goes from 257 to 18 + 243. These are
symbol sizes, excluding padding. For inverted, the minimum-call path
in the inspector is not representative of the frequent path.

The machine check reads linked .eh_frame address intervals for workers
and cold ranges. A second check re-links the same client objects with
a wrapper on the first imported mix call. It walks the live stack with
_Unwind_Backtrace and requires a PC in the expected worker or helper
followed by the Cinch exit frame. The program runs on a runtime thread.
A tail transfer can omit the original worker frame. This tests live
unwinding through an ordinary call and does not simulate throwing.

## Timing and size

Linux x86-64, EPYC 9V74, LLVM 20.1.8. Each experiment used one pinned
logical CPU for sampling on a shared host. After a five-sample pilot, a
21-sample run (three builds per mode) gave shared medians of 2.79 ns
stock, 2.50 with PGO alone and 3.12 with scalar extraction. Another
25-sample run with two fresh client builds gave 2.31, 2.25 and 2.76 ns.
Shared client object text was 1,282 bytes stock, 1,213 PGO, 1,117 guided,
1,242 scalar and 1,205 machine. Across the five small cases, fresh client
build medians in the same order were 3,894, 3,892, 3,984, 3,792 and
3,836 ms. These include compiler startup, IR emission, feedback application
where applicable, compilation and linking. They exclude provider preparation,
the extra training build and execution, and inspection.

To stress code placement, cluster calls 160 distinct workers with staggered
inputs every iteration. Burst hits their rare arms simultaneously. Their
ordinary client objects contain about 40 KiB of text on a machine with
32 KiB L1I. This is a layout stress test without cache miss counters.
Both variants extracted 160 scalar helpers. After a nine-sample cluster
pilot and a 31-sample run of both variants, we rechecked binary digests
and repeated all seven cases for 41 shuffled rounds without rebuilding.
The table reports median ns per iteration at 1,000,001 steps for single
workers and 65,537 for groups. Guided means LLVM IR splitting with PGO.
Machine means late block placement with the same PGO input.

| Case | Stock | PGO | Guided | Scalar | Machine |
|---|---:|---:|---:|---:|---:|
| inverted | 46.84 | 49.77 | 47.70 | 48.13 | 52.27 |
| pressure | 3.55 | 3.58 | 3.43 | 3.55 | 3.60 |
| renamed | 3.00 | 2.49 | 2.47 | 3.14 | 2.62 |
| shared | 2.83 | 2.26 | 2.45 | 2.94 | 2.35 |
| unknown | 3.15 | 3.12 | 2.94 | 3.02 | 3.02 |
| burst | 410.29 | 396.23 | 413.00 | 443.09 | 396.74 |
| cluster | 422.94 | 410.75 | 417.07 | 465.37 | 416.38 |

Relative to PGO alone, paired scalar regressions were 24.9% median on
shared and renamed, 13.0% on cluster and 12.7% on burst. The middle half
of cluster changes ran from +5.5% to +20.5%. Machine splitting was much
closer to PGO, with a paired median of +3.5% on cluster and essentially
zero on burst. For cluster its object text was 40,933 bytes against 40,809
PGO and 43,382 scalar. Unknown was inconclusive and the scalar policy
produces identical PGO IR on inverted and pressure. The differences
there illustrate run-to-run variation. Counting code bytes removed from
the worker would have recommended the wrong change for shared.

## Native compiler comparison

Rebuild all 84 affected Stage 3 modules twice from the same manifest.
Apply either `default<O2>` or `default<O2>,hotcoldsplit`, then use Clang
-O2 code generation with the LLVM IR optimization pipeline disabled.
Use one replacement object per affected module in both binaries and
reuse all other original shards, runtime and library. This isolates the
late pass. The original Stage 3 provides an independent correctness
oracle. Neither experimental binary is installed as a bootstrap stage.

The summed per-module backend times were 91.51 s control and 94.67 s
late, alternating order across modules on two concurrent jobs. These
are single build observations rather than end-to-end cold bootstrap
measurements. Linked text grew from 18,758,606 to 18,780,670 bytes.
Both binaries ran the normal object server. Each request emitted release
IR for a source from the test corpus, with the same base interfaces.
Every result matched stock Stage 3 byte for byte. Medians in milliseconds
exclude server startup, include emission and vary with host load.
Each cell lists control / late. The last column measures process CPU time.

| Source | 9 runs | 15 runs | 17 runs | CPU, 17 runs |
|---|---:|---:|---:|---:|
| fold_loops | 311 / 301 | 373 / 362 | 301 / 290 | 299 / 290 |
| perceus_coalesce_moves | 226 / 194 | 274 / 261 | 197 / 198 | 195 / 197 |
| simd_lex | 197 / 202 | 184 / 192 | 159 / 155 | 159 / 155 |
| string_fast | 524 / 513 | 419 / 390 | 404 / 410 | 404 / 403 |
| cross_call_effects | 288 / 284 | 219 / 217 | 202 / 207 | 202 / 206 |

Only fold_loops improved in all three elapsed-time comparisons.
Its median paired CPU change was -3.7% in the third round, with the
middle half from -6.4% to +2.4%. For every other case the middle half
also included zero. This does not justify a default change. Revisit late
placement with application-specific profiles or evidence of instruction
fetch stalls. Keep the existing required-tail-call path out of standalone
LLVM splitting.

## Reproduction

Use an existing Stage 3, the matching bootstrap rlib, Linux x86-64, LLVM
20 including compiler-rt profile support, and a linker supporting --wrap.
Pin each timing command to an available logical CPU. Standard component
tests and the original eight-mode comparison use

```sh
PYTHONPATH=tooling python3 -m unittest test_cold_outline test_cold_machine
python3 tooling/bench_cold.py --work build/cold --builds 3 --samples 21 \
  --counts 100001 1000001 --shuffle-seed 211 --require-fold \
  --mode stock --mode split --mode guided --mode tuned --mode scalar --mode wide
python3 tooling/check_cold_replay.py --work build/cold
python3 tooling/check_cold_unwind.py --work build/cold
```

The driver automatically includes training and PGO-only controls. To
repeat late machine placement and the two large cases, use

```sh
python3 tooling/bench_cold.py --work build/cold-fresh --fresh-client \
  --mode stock --mode scalar --mode machine --mode guided --builds 2 \
  --counts 100001 1000001 --samples 25 --shuffle-seed 212 --require-fold
python3 tooling/check_cold_unwind.py --work build/cold-fresh
python3 tooling/bench_cold.py --work build/cold-cluster --fixture cluster --fixture burst \
  --mode stock --mode scalar --mode machine --mode guided --builds 2 \
  --counts 10001 65537 --samples 31 --shuffle-seed 213 --require-fold
python3 tooling/resample_cold.py build/cold-cluster
python3 tooling/resample_cold.py build/cold-fresh
```

For the compiler comparison, keep the same build and LLVM tools throughout.
The audit deliberately records the standalone verifier failure. Each
binary is isolated under build/cold-pair.

```sh
python3 tooling/audit_cold.py --all-o2 --jobs 3 > build/cold-audit.json
python3 tooling/build_cold_pair.py build/cold-audit.json
python3 tooling/bench_cold_pair.py --samples 9 --seed 210
python3 tooling/bench_cold_pair.py --samples 15 --seed 211
python3 tooling/bench_cold_pair.py --samples 17 --seed 212
```
