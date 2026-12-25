# Callback argument forwarding

[CT-205](https://github.com/iand675/cinch/issues/273) investigates
[LLVM callback metadata](https://llvm.org/docs/LangRef.html#callback-metadata).
It describes which formal parameter supplies a callback and where the
arguments of a call to that callback come from. This is separate from
the [set of possible target functions](callees.md).

## Native implementation evaluated

The native shared apply worker receives five operands. In zero-based
order these are the closure, argument count, argument vector, target
and entry word. Only index 3 designates the callback. A broker may
identify an argument with a formal only if it passes it through without
inspection or modification. The shared worker reads the frame, merges
stored and incoming arguments, and unpacks the target ABI. Each of its
callback arguments therefore gets -1. The final false flag says there
are no variadic operands to append.

For example, the metadata on a two-argument worker is
`!callback !{!{i64 3, i64 -1, i64 -1, i1 false}}`. Captures count as
worker parameters. An i128 or small pair occupies a single operand
even if stored in two words. A hidden result pointer for a large
aggregate adds one operand. The direct benchmark driver calls formal
zero with a computed iteration count. Neither the generic apply entry
that loads its target from a closure nor a stub that passes a constant
worker has a callback formal.

The implementation also handles LLVM module splitting. A definition
carries metadata after function attributes. Its declaration in another
shard requires metadata immediately after `declare`. The sharder moves
the attachment there and retains referenced metadata nodes.

## Independent forwarding check

Run `python3 -B tooling/calibrate_callback_broker.py`. Four clients call
a separately linked broker. The broker either lacks metadata, forwards
6 as an untouched second argument, inspects it while passing it through,
or adds one. Only the untouched case promises forwarding. The worker
multiplies by seven. The caller verifies 42 or 49 after linking against
the real implementation.

All 16 executions passed with LLVM 20.1.8 on x86-64 Linux. The Attributor
pass reduced the worker to a constant 42 only in the forwarding case.
Verification alone, IPSCCP and the default O2 pipeline did not fold that
worker. This distinguishes an effective mapping from a merely
well-formed annotation. The native worker cannot promise this mapping.

## Stage 3 decision

Keep native emission disabled. The candidate compiler on the local
`lane/broker-validation` branch reached a bootstrap fixed point. Six
sharder tests, the Core arity test and the native test with a separately
built provider passed. The native test checks the actual calls for a
unary scalar, a closure with two captures, a pair return, and two
large aggregate returns with different parameter layouts. A visible
provider allowed direct calls to eliminate three of the broker shapes.
Compiling it separately kept all five observable.

In both the Stage 2 smoke comparison and the paired Stage 3 comparison,
all 14 raw broker signatures across seven workloads were correct.
Clang 20.1.8 at O2 turned three singleton helper calls into direct calls.
The optimized helper then had only three formals, but its metadata still
named operand 3. This occurred for the single effectful target, the
opaque provider and its body edit. Running `opt -passes=verify` on
the optimized IR succeeded. The benchmark therefore checks the actual
signature as well as running the programs. Use `--require-fold` to
turn missing or stale annotations into a failure.

Reproduce with a Stage 3 build of `b7aafa7b7` as baseline and
`8ce365e3c` as candidate. Rebuild the bootstrap tool in the candidate
checkout to include the sharder change.

```sh
taskset -c 4 python3 -B tooling/bench_callback_broker.py \
  --baseline "$CT206_STAGE" --stage build/bootstrap/stage3 \
  --work build/broker-paired --builds 3 --samples 15 --shuffle-seed 1205 \
  --counts 100001 1000001 5000000
```

| Case | Object text bytes both | Build ms baseline → candidate | ns/call baseline → candidate |
| --- | ---: | ---: | ---: |
| 13 targets | 2530 | 3056 → 3765 | 15.206 → 15.608 |
| Renamed | 2530 | 3219 → 3397 | 15.838 → 15.797 |
| 16 targets | 2754 | 2940 → 3789 | 29.881 → 28.868 |
| Opaque | 1762 | 9705 → 10535 | 30.455 → 29.814 |
| Provider edit | 1762 | 10940 → 11180 | 24.648 → 26.491 |
| One effectful worker | 1602 | 3502 → 3001 | 13.246 → 12.034 |
| Two effectful workers | 1778 | 3558 → 3403 | 23.168 → 23.453 |

These are five-million-call runtime medians and clean build medians
under variable host load. Both runs produced byte-identical executables
in every pair. Object code, allocation checks and leak results agreed.
There is no code generation benefit here to justify an invalid mapping
after optimization. Revisit for a broker with true argument forwarding
and a pipeline that preserves the mapping as signatures change.
