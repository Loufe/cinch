# Allocation bounds on consuming traversals

[CT-215](https://github.com/iand675/cinch/issues/283) strengthens the
existing in-place and bounded allocation contracts. A destructive update
requires the last reference to the storage it will reuse. An unrestricted
call outside a checked contract can retain another reference. In that case
runtime uniqueness tests protect the original by copying shared nodes.

## What is proved

The [checker](../compiler/cinch/infer/fip.cinch) computes which parameters
each local in-place function may consume. It tracks the origins of values
through aliases, pattern fields, choices, tuples and calls. The summary
can grow as callees reveal new consumed parameters. A selector read only
to decide a branch does not become an owner of its selected result.
Consuming operations inside a selector still count.

A bounded caller must establish deep uniqueness of an argument that can
supply reusable storage. For example, a fresh list head cannot establish
that its tail is unique. Siblings, later uses and aliases from either arm
of a preceding branch can prevent a move. Earlier uses are conservatively
retained when their lifetime is unknown. A proof local to an alternative
never flows out of that alternative.

A guard runs before the matcher commits to a row. Its scrutinee and fields
remain available to the fallback, even if the next pattern introduces
different variable names. An allocation in the guard or its strict prefix
is added to the maximum of the success and fallthrough costs. For example,
a failed guard building one list cell followed by a fallback building one
more needs a budget of two. Accounting for mutually exclusive continuations
by a maximum alone would accept a budget of one.

## Honoring the bound in generated code

Three changes were needed after checking source ownership.

1. The [specializer](../compiler/cinch/partial-eval/spec.cinch) can redirect
   a call to an existing clone. When this removes the last use of a strict
   binding without adding a clone, it now runs dead code elimination once
   for the affected clause. A new clone already triggers reduction for
   the whole round. A regression requires an observable prefix to execute
   exactly once.
2. A selected list can still have multiple owners at the call instruction.
   The [shared choice analysis](../compiler/cinch/core/choice.cinch) isolates
   one argument of a direct call. It permits strict aliases with no other
   uses and passive sibling arguments, including Unit slots introduced by
   specialization. The [emitter](../compiler/cinch/runtime-ir/choice.cinch)
   evaluates the choice into an owned word. Only after the existing call
   planner approves moving that word can it release the old roots before
   the call. A case consuming the result cannot keep managed locals alive
   across this transfer. Hidden captures, pending cleanup and suspension
   are outside the rule.
3. Returning a sum in registers could leave a matched parent live while a
   recursive call processed its tail. In that case a singleton test passes
   because the first node never needs to be allocated. A second node
   reveals the copy. The sum-return planner now recognizes recursion
   inside constructor fields too. Recursive workers with managed payloads
   keep the normal consuming entry. Scalar sums retain the register path.

This is a restricted structural analysis of the supported Core fragment.
It does not certify arbitrary caller ownership, peak process memory,
physical allocator traffic or the behavior of foreign implementations.
The generated-code checks below independently test the predicted counts.

## Workload and independent checks

[bench_contracts.py](../tooling/bench_contracts.py) builds a producer
in a separate layer and discards its source before client compilation.
Every client consumes ascending I64 lists in chunks. Timing begins after
each chunk is built and ends after the updated checksum and any retained
original checksum. Counts include production. The direct fold adds one
during hashing, avoiding materialization of the updated list entirely.
It is a throughput reference for a consumer needing just a checksum.

The observable control learns the stop from the visiting callback. Its
last producer chunk can therefore extend past the stop. The driver
checks every callback value and rejects any extra visit. A second oracle
checks the closed form of the rolling checksums, number of completed
chunks and visit count. The no-selection path still produces a list and
discards it without walking it.

The untimed [replay](../tooling/contract_traffic.py) instruments client
field loads and actual uniqueness decisions in emitted IR before LLVM
optimization. It excludes producer and runtime reads. These are logical
payload word loads, not cache events. Each visited node contributes two
words per pass. The direct and observed folds need one pass, the updated
checksum needs two, and retaining the original for a second checksum
needs three. Each shared decision must explain exactly one additional
managed allocation. The independent instrumented run must also pass the
checksum, stop and leak checks.

## Paired Linux measurements

With the same base objects and Clang 20, the conditional call on the
selected update branch produced the following counts at 12,290 elements
in chunks of 4,096. The baseline was the self-hosted CT-214 compiler.

| Counter | Before | After |
| --- | ---: | ---: |
| Heap headers including the producer | 24,580 | 12,290 |
| Successful uniqueness tests | 0 | 12,290 |
| Client field reads | 49,160 | 49,160 |
| Live headers at exit | 0 | 0 |

Retaining an alias still required 24,580 headers. The manual traversal
read 24,580 fields, so eliminating the copy leaves a separate opportunity
to reduce reads. Across four paired sweeps at 1,000,001 elements (seeds
252–255, chunk sizes 64, 4096, 65536 and 4096), median paired time per
callback on the selected update branch fell by 53–68%. Other builds
were running on this host. The counter change is the reproducible result.
