# Consumer-selected stream entries

[CT-212](https://github.com/iand675/cinch/issues/280) asks whether a consumer
can choose between scalar and grouped traversal without paying for indirect
calls or reading past the end of demand. Cinch programs can already represent
the alternatives as a product of functions and demand as a sum. The Stage 3
compiler now specializes that combination in two independent steps.

## Choosing an entry

In the [workload](../tooling/data/bundle-runners.cinch), the consumer takes a
demand tag and a product containing two folds. One fold advances by one read,
the other by up to four. The program tells the compiler which entry it needs.
The optimizer does not assume that wider traversal is profitable, nor that
two functions necessarily compute the same result.

The [dispatch pass](../compiler/cinch/partial-eval/dispatch.cinch) consults
definitions already admitted as adapters in the current lowering scope.
Match actuals to formal parameters and fields by binder ID, then select the
first matching nullary constructor arm. Accept a direct application of a
bound function only when the replacement preserves the result and effect
contracts. The product entries must be closed monomorphic globals with known
positive arity. Dropping the construction is safe because evaluating the
actuals cannot execute a read, trap or run a nullary function. An effectful
initializer for even an unused entry prevents this transformation.

The resolved call immediately enters ordinary callback specialization.
Deferring it to the next pass removed the other runner but kept the callback
indirect inside each lane. Resolving it earlier exposes both to specialization.
Opaque demand retains the runtime choice. Neither the order of the fields
nor the spelling of the functions determines the choice.

## Consuming one step

A runner may still allocate a source result for each read. When an effectful
call is the scrutinee of a case, expose a small monomorphic producer with
machine-word inputs. Preserve its strict prefix bindings and conditionals.
Each constructor must occur at just one leaf. At each leaf, bind its word
fields to the matching consumer arm, using fresh IDs for ignored fields.
Reject a guarded arm, an unsupported intervening pattern, a repeated leaf,
a nontrivial payload expression, or mismatched contracts. No consumer arm
is duplicated. The transformation processes one step at a time and never
moves a read across a consumer decision.

The benchmark's four-lane loop checks the result of each lane. A skip
advances without visiting. An accepted visit must return permission before
the next read, even within a group. A final short group needs no padding.
A stop on the last item must not read EOF. The standard library's buffered
adapter produces actual batches and is unsuitable for implementing these
per-element semantics.

## Validating specialized loops

The existing [simulation](loop-specialization.md) previously opened a
function by removing one leading let per argument. The inliner substitutes
trivial arguments, so a body could lack those lets or begin with an
unrelated user binding. In the latter case the old simulation could omit
an observable read. The new shared clause-instantiation routine returns the
formal parameters separately. The validator binds already evaluated values
in a lexical environment and interprets the entire body. Entry validation
compares factory forwarding against those same parameters.

[Run.LoopSimulation](../compiler/programs/Run.LoopSimulation.cinch) checks
a correct worker and mutations that omit or reorder observations. Linking
the same test against the old validator reproduced acceptance of an omitted
read. The new validator rejected that mutation and accepted the correct
worker. This repair also restores successful validation on simple countdown
loops with literal and local arguments.

## Coverage and library checks

A sole equation may eliminate an uninhabited argument. It cannot overlap
a preceding equation. The checker now skips the overlap test in that case
and still checks exhaustiveness. The pattern fixtures include both empty
eliminators and genuinely incomplete cases.

Both directions of a tree vector fold now carry decreasing natural-number
bounds on the number of descents and unvisited children. The root shift
bounds the depth of a valid vector. Slot indices stay machine words.
The regression folds a multilevel append in both directions. No vector
speedup is inferred from the stream experiment.

The widening test derives its callback tag from the runtime byte length
of a string. With literal tags, partial evaluation selected a single arm
before the sixteen-target limit could apply. The test continues to require
indirect dispatch at the seventeen-target join, including after renaming.

## Experimental controls

The benchmark builds an independent provider exporting an opaque effectful
read, deletes its source and compiles the client against the provider layer.
The runner and selection function are visible in the client. A provider
that hides the selector body cannot be specialized by this pass. The
bootstrap base does not include stream/fold, so the generic control extracts
the actual pull definition from the checked-out library.

The C driver independently verifies every read and visit. It aborts on
reordering, an extra read after a stop, a second selector call or a missing
visit. A separate Python oracle checks the ordered checksum, reads and visits.
Each compiler runs 756 histories per mode, including filtered inputs, both
opaque selections, lengths around four and eight, stops in every lane and
stops on either side of the final accepted item. Full drains count source
items. Early stops count accepted visits and leave a live source of
2 × count + 8 items before the first read.

## Results on x86-64 Linux, Clang 20.1.8

Both compilers used the same base interface and runtime. Stages 2 and 3
of the candidate produced identical executables (SHA-256 prefix
`7f9ef7953c93`). The previously verified CT-211 executable was
`45f0aa78c52b`. Both sides built each of the 16 clients twice per mode.
An earlier build with the optimizer modules linked individually produced
identical client IR and binaries on all 32 comparisons per mode.

This table counts runtime header allocations during a 257-item drain.
The text columns give client object code size in bytes.

| Consumer | CT-211 | Dispatch only | Both passes | Old text | New text |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scalar | 515 | 257 | 0 | 3186 | 1042 |
| Four lanes | 515 | 257 | 0 | 3186 | 1186 |
| Direct scalar runner | 257 | 257 | 0 | 1490 | 1042 |
| Direct four-lane runner | 257 | 257 | 0 | 1746 | 1186 |
| Handwritten | 0 | 0 | 0 | 1042 | 1042 |
| Pull | 257 | 257 | 257 | 1314 | 1314 |
| Runtime selection | 515 | 515 | 258 | 3394 | 3314 |

Filtering reduced the initial known-selection count to 451. All known
selections still reached zero. The selected and corresponding direct
runners produced identical binaries. The runtime selector retained both
runners and one selector call. Pull and handwritten controls retained their
original binary hashes. The stricter `--require-fold` gate rejects the
dispatch-only experiment on a single item, even though its call graph
selects the right runner.

At 1,000,001 units, the following are medians of paired percentage changes
in time, first with 41 pairs and then with 31 independently shuffled pairs.
A negative number means less time. Each run used two warmup pairs and one
logical CPU. Other builds shared the machine, so compare within pairs.

| Consumer | Drain, 41 | Drain, 31 | Halt, 41 | Halt, 31 |
| --- | ---: | ---: | ---: | ---: |
| Scalar | −88.6% | −88.6% | −90.7% | −88.7% |
| Four lanes | −87.8% | −88.0% | −88.4% | −87.3% |
| Scalar with filtering | −88.7% | −88.9% | −90.6% | −88.1% |
| Four lanes with filtering | −92.1% | −89.7% | −91.3% | −89.6% |
| Runtime selection | −32.0% | −43.8% | −25.3% | −32.7% |
| Handwritten | −2.0% | +0.1% | −0.6% | −0.9% |

The large gain comes from eliminating intermediate steps and specializing
the callback. Grouping by four does not consistently improve on the scalar
worker. It adds 144 bytes in the unfiltered case. Keep the consumer in
control of that choice. Absolute build times varied under concurrent load.
The primary Stage 3 build peaked at 2.31 GiB versus 2.29 GiB for CT-211.
The changed-source check reached 2.68 GiB versus 2.67 GiB. Both exceed the
historical telemetry reference. These measurements do not establish a
compile-time speedup.

## Reproduction

Set STAGE to the frozen directory containing base.cpk and base-objects.json.
Set OLD and NEW to the two compiler executable paths and OUT to a fresh
directory. Build the bootstrap library in release mode first. On Linux,
use a CPU in the allowed affinity set for CPU.

```bash
export CINCH_BOOTSTRAP_RLIB="$PWD/tools/cinch-bootstrap/target/release/libcinch_bootstrap.rlib"
for mode in all halt; do
  extra=()
  seed=220
  if [[ $mode == halt ]]; then extra=(--halt); seed=221; fi
  python3 tooling/bench_bundle.py --stage "$STAGE" --compiler "$NEW" \
    --baseline-compiler "$OLD" --work "$OUT/$mode" --builds 2 --samples 9 \
    --counts 1001 100001 1000001 --shuffle-seed "$seed" --require-fold "${extra[@]}"
  taskset -c "$CPU" python3 tooling/resample_bundle.py "$OUT/$mode" \
    --counts 1001 100001 1000001 --samples 41 --seed "$((seed + 2))"
  taskset -c "$CPU" python3 tooling/resample_bundle.py "$OUT/$mode" \
    --counts 1000001 --samples 31 --seed "$((seed + 4))" \
    --case scalar --case chunk4 --case manual --case opaque \
    --case scalar-filter --case chunk4-filter --case manual-filter
done
```
