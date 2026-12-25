# Joining independent continuations

[CT-214](https://github.com/iand675/cinch/issues/282) asks when a pair
of pending actions can run together. Cinch already checks parallel
callbacks and provides a synchronous runtime join. The new
[rounds driver](../packages/stdlib/effect/parallel.cinch) adds checkpoint,
cancellation and error semantics. Two changes to the native emitter reduce
the cost of each join.

## Scheduling and failure

A state is a committed checkpoint. Before the first launch and after
every successful commit, the decision function chooses Finish, Cancel or
Run. Finish and Cancel return that checkpoint. On Run, the caller's pure
work function produces two results. A caller can use ordinary sequential
evaluation or a checked `parBoth` with literal callbacks. At a parallel
join, the current participant runs the left action. If another participant
can help, the runtime publishes the right action. Otherwise the caller
runs both. Either way both complete before the pair becomes observable.

A failed round leaves the checkpoint unchanged. A left error takes
precedence over a right error regardless of completion order. Two successes
pass their payloads to the commit function in source order. No work starts
after a stop or error. This gives cooperative cancellation between rounds.
A divergent action can keep the join pending indefinitely. A runtime fault
is outside the Result protocol. The driver cannot preempt a running task.

The work function remains at the checked launch site. This keeps capture
and effect checks on the actual actions. A mutable capture cannot be
published to both participants. A linear resource may be moved once.
The driver never reorders effect handlers or speculates past an effect.
Use the separate asynchronous task API for IO and in-flight cancellation.
Its completion-order failure policy does not supply deterministic left
priority. The [tests](../seed/tests/cinch/parallel/pure_rounds.cinch)
include a divergent sentinel after a terminal decision, simultaneous
errors and heterogeneous managed results.

## Lifetime through the barrier

The [join emitter](../compiler/cinch/runtime-ir/parallel-join.cinch)
evaluates operands in source order. The runtime borrows both until it
drains the published job or executes it locally. Its two output words
belong to the caller. A fixed entry slot holds them across the call and
is reused on each loop back edge. An inner join has a distinct slot.
The emitter drops the two callback references after the barrier.

For immediate pair destructuring, each result has a cleanup root. Both
survive guard failure and remain available to subsequent alternatives.
The selected exit drops unused roots. A binding of the whole pair still
materializes the tuple. A returned closure is a result with its own
lifetime. It cannot inherit scratch storage from its producer.

The [frame optimization](../compiler/cinch/runtime-ir/join-frame.cinch)
applies only to directly supplied lambdas with a saturated one-argument
application, one to twelve raw captures and a supported inline description.
The header uses the runtime's non-counted static encoding. The storage
itself lasts only through the activation. Neither callback can escape
through the runtime join, and no captured pointer requires the publication
walk. Managed captures retain the normal heap closure and marking rules.
Tracing uses the ordinary closure path. The optimization does not apply
to arbitrary higher-order calls.

## Workload

The [client generator](../tooling/continuation_workload.py) builds the
simulation provider and scheduler as separate import layers. Their sources
are removed before client compilation. Two I64 checkpoints advance by a
wrapping affine recurrence. Only the current values and tick budget are
needed. There is no input buffer to read ahead. Each timed tick advances
both streams and includes any first-use worker startup. The independent
reference computes both final states by modular exponentiation. The
effectful control also checks each intermediate checkpoint in order.
Tests include zero work, an incomplete final chunk, stops on either side
of a boundary and a stop beyond the end.

## Timing and adoption

The CT-213 and CT-214 compilers used the same frozen library objects and
Clang 20.1.8 on x86-64 Linux. Each compiled all six clients twice. Every
client on both sides passed 47 boundary checks for each of two worker
budgets, or 1,128 executions. Two different identifiers for the direct
loop test the same optimization. For the stack test the process set
`CINCH_STACK_SIZE=1M` because the runtime reserves its own thread stacks.
CT-213 exhausted the stack with status 73 for both spellings on one and
two participants. CT-214 completed all four 300,001-join runs with one
managed allocation each and no leaks.

At four chunks the original direct loop allocated 13 managed blocks.
Eliminating the result tuple brought this to nine in the first trial.
Moving the two raw closures into the frame brought it to one, independent
of chunk count. The direct client shrank from 2,594 to 2,466 text bytes.
The imported scheduler went from 28 to 20 blocks and from 4,018 to
4,034 text bytes. On this success path it still creates two Result
values, their pair and a new checkpoint each round. Changing its nested
patterns to separate matches did not eliminate that pair. The generic
driver retains its error and cancellation semantics.

The table reports median CT-214 ns per tick at 1,000,001 ticks, with
two participants and randomized paired compiler comparisons. The change
column is the median paired change for the direct join against CT-213.
The serial column is a handwritten chunk loop on the same input.

| Chunk | Pairs | Serial | Direct join | Renamed | Imported rounds | Direct change |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 23 | 7.89 | 9.14 | 9.89 | 10.10 | −17.3% |
| 4,096 | 31 | 8.26 | 5.11 | 6.46 | 5.07 | +0.8% |
| 4,096 repeat | 31 | 8.12 | 5.10 | 5.14 | 5.03 | +1.5% |
| 65,536 | 23 | 7.99 | 4.87 | 4.72 | 4.90 | −2.0% |

At 64 ticks both spellings improved against CT-213 on one participant
too (10.4% and 14.7%). They remained slower than the serial loop.
Coarser chunks amortize pool publication. The 4,096-tick compiler
comparisons straddled zero across their interquartile ranges. Most
of the gain over serial there comes from scheduling independent work
on two participants. With only 4,097 ticks total, direct execution
took 21–36 ns per tick at this chunk size against about 7.35 serial.
Pool startup is inside the measurement and highly variable. Keep
scheduling explicit. Enable the lifetime improvements for checked joins
without imposing a global chunk threshold.

## Verification

The CT-213 seed produced a changed compiler. An additional convergence
hop yielded identical Stage 2 and Stage 3 executable, packed IR and
base interface hashes. The bootstrap smoke, interface consumer and
changed-source checks completed. The enclosing process returned status
one despite logging a fixed point. A separate status command succeeded
and an independent check of both stage manifests confirmed the hashes.
The initial Stage 3 build used 465.5 seconds of wall time, 1,372.1 CPU
seconds and 2.36 GiB peak RSS. The telemetry flagged CPU, memory and
packed IR growth against the repository reference. Those historical
comparisons do not isolate this change.

The fixture driver now consults the selected library before supplying
optional modules. This avoids installing a second copy of `data/array`.
The native library imports a socket disposal dictionary that requires
bounded TCP. The WebAssembly test runner omits those native roots and
the corresponding generated import, then builds and validates the
resulting target library against the selected provider. Direct user
imports still face the target's normal capability checks.

The final Stage 3 run passed all 35 parallel tests and three join tests.
That includes checking that both cooperative and native IR use the
matching worker and join entry points, assembling the cooperative
WebAssembly object, and requiring the same native checksum with one,
two, four, eight and sixteen participants. The dedicated rounds tests
ran with one, two and four participants under leak checking. All six
explicit TCP deadline and cancellation requests in the negative test
were still rejected for freestanding WebAssembly.

### Reproduce

BASE names the fixed Stage 3 library directory. OLD and NEW name the
two saved compiler executables. Adjust CPU affinity to the machine.

```sh
tooling/bootstrap.sh --seed-stage3 "$OLD" -j 4 check
tooling/run-stage-targets.sh --stage 3 parallel_join parallel
tooling/run-stage-targets.sh --stage 3 --filter bounded_network_calls_refuse_freestanding_wasm net_deadline
python3 tooling/bench_continuations.py --stage "$BASE" --compiler "$NEW" \
  --baseline-compiler "$OLD" --work build/joins-verified --builds 2 \
  --counts 4097 100003 1000001 --samples 9 --require-fold
for sweep in '241 2 4096 31' '242 1 4096 23' '243 2 64 23' '244 1 64 23' \
             '245 2 65536 23' '246 1 65536 23' '247 2 4096 31'
do
  set -- $sweep
  taskset -c 3,4 python3 tooling/resample_continuations.py build/joins-verified \
    --seed "$1" --threads "$2" --chunk "$3" --samples "$4"
done
```
