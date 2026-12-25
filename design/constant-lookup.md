# Constant callback results

[CT-202](https://github.com/iand675/cinch/issues/270) evaluates an exact
application once its callee and all arguments are known. With two targets
that add 12 or multiply by 5, dispatch at 11 can select between 23 and 55.
The selection itself can still depend on runtime input.

## Where the rule belongs

An initial implementation evaluated each arm as lambda-set analysis built
a dispatch cascade. The worker benchmark lost both callback calls, but the
tail benchmark retained both. Contification had moved 11
into a new nullary producer. The compiler saw a variable at the callback
site. Later inlining exposed 11 in LLVM, too late for Core to use it.
A second experiment folded direct applications during online partial
evaluation but still missed the nullary reference. The final rule also
evaluates a local zero-argument scalar definition under the same checks.
Existing let propagation carries its result into either dispatch arm.
This also covers ordinary direct calls with literal arguments.

The arity traversal builds a local index of eligible clauses for each
partial evaluation round. No result travels in an interface or survives
between compilations. A separately built function without a local body
has no entry. At an open dispatch site the existing guard establishes the
callee on the matching arm. A successful evaluation on that arm says
nothing about the remaining arms or the indirect fallback.

## Conditions for removing a call

* Require a single monomorphic clause with ordinary pure arrows, no
  dictionaries, openings or private types, and only variable or wildcard
  parameters. Operands and results must have concrete fixed-width integer
  or boolean types. Check the original application spine for effects,
  value role and empty type arguments.
* Bind exactly one type-matched literal per parameter. This includes
  captured arguments and unused wildcards. A closure environment read
  or a dynamic argument prevents evaluation. The original code that
  evaluates the closure and strict arguments remains in its scope.
* Interpret literals, bound locals, strict lets and the selected arm of
  a conditional. Interpret only recognized machine operations using the
  compiler's existing integer folder. A foreign function with a familiar
  name cannot serve as an intrinsic in the interpreter. Division,
  remainder, arbitrary calls, recursive calls and effectful applications
  fail evaluation. Every strict right-hand side must succeed, even if its
  value is dead. The normal-return summary from CT-201 cannot prove this.
* Require a literal result matching both the body and application type.
  The evaluator produces no residual code and never substitutes a function
  body into the caller. This allows complete evaluation of a function
  marked `#[noinline]` while respecting the inlining restriction.
* Limit indexed bodies to 256 Core nodes and interpretation depth to 48.
  Neither limit affects semantics. Failure returns control to ordinary PE.

## Regression coverage

`constant_lookup` uses a separately compiled provider to drive a local
worker. It inspects calls reachable through borrowed workers and requires
the precomputed values 48 and 85. Dynamic captures, changing arguments,
and a provider-supplied target must retain their runtime semantics.
The provider body changes without changing the client or the signature.
The expected output changes from 717 to 817. The test repeats under
renaming and checks ownership at process exit.

`bootstrap_uniform_return` also exercises the evaluator directly on Core.
It checks signed overflow followed by a comparison and declines an
unbound local, a dynamic operand, a forged foreign operation, an unused
effect and an unused division by zero.

## Stage 3 measurements

Linux x86-64, Clang 20.1.8, CT-201 (`a1289e10c`) versus CT-202
(compiler through `07e696862`). Both reached a bootstrap fixed point.
Peak Stage 3 RSS was 2.29 GiB for each build. The interface package grew
from 90.9 to 91.0 MiB. Both measurements exceed the bootstrap's historical
macOS thresholds. Cache reuse differed between bootstraps.

Each row counts static calls to the selected targets in application code.
LLVM can copy a loop into another function, which is why the baseline
tail case has four optimized call sites. Object sizes include the driver
entry points emitted by Cinch and exclude the separately compiled C driver.

| Workload | Emitted calls before → after | Optimized calls before → after | Object text bytes before → after |
| --- | ---: | ---: | ---: |
| Worker | 2 → 0 | 2 → 0 | 1,090 → 1,042 |
| Worker, handwritten | 0 → 0 | 0 → 0 | 1,058 → 1,058 |
| Dynamic capture | 2 → 1 | 2 → 1 | 1,410 → 1,394 |
| Dynamic argument | 2 → 2 | 2 → 2 | 1,074 → 1,074 |
| Tail | 2 → 0 | 4 → 0 | 1,106 → 1,250 |
| Tail, handwritten | 0 → 0 | 0 → 0 | 1,250 → 1,250 |

The optimized worker selects 23 or 55 and adds the live argument.
In the linked executable two calls to `left` and `right` became a test,
`setne`, a five-bit shift and two additions. LLVM unrolled the tail loop
four times and emitted a remainder loop. Its object disassembly matched
the handwritten tail version exactly, at a cost of 144 extra text bytes
over the original. The dynamic-argument control retained identical
assembly across compiler versions. Allocation reports matched for each
pair at 0, 1, 2 and 257 iterations. At 257 iterations the capture case
allocated and freed 129 closure headers. Every case had zero leaks.

The first run used three fresh builds per variant and 15 randomized
samples per size while regression tests ran. At five million iterations
the worker went from 2.95 to 1.63 ns per callback, and the tail case
from 1.61 to 0.57. The second run used another shuffle seed, five builds
and 41 samples with two warmups after the tests stopped.

Times below are medians ± median absolute deviation in ns per callback.
The last column reports median clean build time in seconds, including
emission into a fresh directory, Clang optimization and linking.

| Case | 100,001 calls | 1,000,001 calls | 5,000,000 calls | Build (s) |
| --- | ---: | ---: | ---: | ---: |
| Worker before | 2.619 ± 0.046 | 2.914 ± 0.166 | 2.860 ± 0.147 | 5.06 |
| Worker after | 1.363 ± 0.009 | 1.465 ± 0.069 | 1.513 ± 0.095 | 4.58 |
| Worker manual | 1.354 ± 0.000 | 1.488 ± 0.087 | 1.514 ± 0.097 | 4.93 |
| Tail before | 1.364 ± 0.009 | 1.585 ± 0.135 | 1.494 ± 0.058 | 4.40 |
| Tail after | 0.542 ± 0.000 | 0.588 ± 0.047 | 0.580 ± 0.026 | 4.84 |
| Tail manual | 0.542 ± 0.000 | 0.590 ± 0.049 | 0.602 ± 0.032 | 4.56 |
| Capture before | 8.267 ± 0.606 | 7.859 ± 0.287 | 8.010 ± 0.391 | 4.64 |
| Capture after | 7.204 ± 0.472 | 7.134 ± 0.222 | 7.172 ± 0.272 | 4.81 |
| Dynamic before | 2.806 ± 0.234 | 2.790 ± 0.117 | 2.832 ± 0.078 | 4.42 |
| Dynamic after | 2.573 ± 0.000 | 2.802 ± 0.107 | 2.862 ± 0.155 | 4.61 |

Keep the optimization enabled. The two constant-input paths consistently
approached the handwritten versions, with 47% and 61% lower median time at
five million iterations. The dynamic case showed no reliable difference.
Each variant's disassembly matched across both rounds. Small build-time
changes varied in sign, including for the unchanged manual controls.
These data establish a runtime benefit on these workloads only.

Reproduce on an available CPU with a saved CT-201 Stage 3 directory.

```sh
taskset -c 4 python3 -B tooling/bench_callback_lookup.py \
  --baseline "$CT201_STAGE" --stage build/bootstrap/stage3 \
  --work build/lookup-paired --builds 3 --samples 15 --shuffle-seed 202 \
  --counts 100001 1000001 5000000 --require-fold
taskset -c 4 python3 -B tooling/bench_callback_lookup.py \
  --baseline "$CT201_STAGE" --stage build/bootstrap/stage3 \
  --work build/lookup-repeat --builds 5 --samples 41 --shuffle-seed 1202 \
  --counts 100001 1000001 5000000 --require-fold
```
