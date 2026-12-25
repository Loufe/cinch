# Uniform callback results

[CT-201](https://github.com/iand675/cinch/issues/269) separates two questions
at an indirect application. Which entry will run? What can the caller know
if it returns? A dispatcher can have an unknown entry and a known result.

## Rule

For a monomorphic call with a nonempty, closed set of targets from the
settled lambda-set analysis, check **every** (function, filled count) pair.
Require a local, eligible, monomorphic definition and an exact match between
its arity and the sum of filled and supplied arguments. Each definition must
return the same literal of the same concrete scalar type as the application.
Compare literal text and type without stripping casts or refinements.

The summary follows strict let bodies, both branches of a conditional and
every case alternative, including guarded arms. It deliberately omits
unknown exits, mixed literals, handler bodies, arbitrary computations,
and values that would require reconstructing a closure or data structure.
The supported forms are integer literals, characters and boolean constructors.
Failure to summarize any arm invalidates the entire fact.

The summary lives in the local definition index and is recomputed with it.
No object or interface supplies a literal. Imported higher-order flow facts
can describe a target, but a separately compiled target without a local
definition contributes no result. Open sets cannot be made exhaustive by
discarding inconvenient candidates, even when all remaining guards agree.

## Evaluation and ownership

The transformation binds the complete call to a fresh local and yields the
literal. If the application was already let-bound, that original binder
receives the literal inside the fresh binding. This exposes the value to
partial evaluation without copying the call into each use. The temporary
is scoped by its fresh ID, including when a result has multiple uses.

On a normal exit, the selected arm contributes the proved scalar value.
On any other exit the continuation cannot observe the replacement. The
evaluation of the head, arguments, closure captures, effects and possible
failure stays in the original call. A pure application can still use the
existing dispatch rewrite. An effectful spine keeps its indirect call.
Only the independent discardability analysis may drop an unused binding.
This is a compiler argument, not a machine-checked proof.

## Reproduction

Run the `uniform_return` integration target with the seed and with Stage 3.
It checks exact output order and leak balance, changes just the provider
body, and repeats under different module and function names. The Stage 3
checks inspect the arguments to the external observer in emitted client IR.

Run the paired benchmark with a verified baseline and candidate.

```sh
python3 tooling/bench_uniform_return.py --baseline "$BASELINE" \
  --stage build/bootstrap/stage3 --require-fold
```

The driver checks every argument in descending order, callback parity and
the number of times the conditional effect ran. Compare the uniform case
with both the mixed-return control and the handwritten constant consumer.
A surviving conditional effect in the mixed case is required. The report
keeps raw samples and compiler hashes. Compare emitted and optimized IR
separately because LLVM may recover a constant even when Core did not.

## Linux x86-64 results

Compared `c8348fcce` with the CT-201 compiler changes in `ec2e51c05`
using Clang 20.1.8. Both bootstrap ladders reached a fixed point. The
first Stage 1 comparison and both Stage 3 rounds agreed on the code shape.
The observer regression failed on the old compiler at the first positive
case and passed on the new compiler.

| Stage 3 workload | Conditional calls before LLVM | After LLVM | Object text bytes |
| --- | ---: | ---: | ---: |
| Indirect, baseline | 1 | 1 | 1,394 |
| Indirect, candidate | 0 | 0 | 1,362 |
| Indirect, manual | 0 | 0 | 1,362 |
| Mixed results, both | 1 | 1 | 1,394 |
| Local dispatch, both | 2 | 0 | 1,090 |
| Local dispatch, manual | 0 | 0 | 1,090 |

The candidate indirect object's disassembly matched the manual version
exactly. The mixed control retained its conditional call. For a local
choice, earlier simplification split the call into direct branches, then
LLVM already eliminated both checks. There was no machine-code benefit
on that path. The whole program reported 11 allocation blocks and no
leaks at each checked size (0, 1, 2 and 257) in the final run.

Stage 3 runs used 3 then 5 builds per variant and 15 then 31 timing samples
per size. The latter run's median end-to-end build times for the indirect
case were 6.10 s before and 5.55 s after. Concurrent tests and differing
cache states make those numbers unsuitable for a compile-time speed claim.
The bootstrap also flagged CPU, memory and artifact sizes against its
historical macOS reference. On this host the baseline and candidate
Stage 3 peak RSS were 2.28 and 2.31 GiB, and both interface packages
rounded to 90.9 MiB. Stage 3 CPU time was 821 and 913 seconds respectively
under different concurrent loads. Compiler overhead needs isolated repeats.

With the builds and tests stopped, a final timing pass pinned the process
to CPU 4 and randomized all ten variants per round using seed 201, two
warmups and 41 samples. Entries are median ± median absolute deviation
in ns per callback, including the driver's order checks.

| Calls | Baseline | Candidate | Manual with candidate compiler |
| ---: | ---: | ---: | ---: |
| 100,001 | 20.89 ± 1.43 | 21.03 ± 1.46 | 20.81 ± 1.15 |
| 1,000,001 | 21.49 ± 1.33 | 21.36 ± 1.54 | 21.10 ± 1.69 |
| 5,000,000 | 20.55 ± 1.57 | 20.35 ± 1.51 | 20.07 ± 2.24 |

The 32-byte reduction and elimination of the conditional call are
reproducible. The timing differences are within run-to-run variation.
This experiment gives no reliable evidence of a throughput gain.
Reproduce the timing protocol on an available CPU with the following command.

```sh
taskset -c 4 python3 tooling/bench_uniform_return.py --baseline "$BASELINE" \
  --builds 5 --samples 41 --shuffle-seed 201 --counts 100001 1000001 5000000 \
  --require-fold
```
