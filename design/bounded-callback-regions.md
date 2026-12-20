# A fixed-size callback region per request

CT-038 builds on the binding lifetime experiment in CT-037. The current
compiler already knows how to put individual closures in a frame when the
callee consumes them synchronously. A group can use the same return as its
reclamation point if every member satisfies that check and there is no
suspension in the group. This experiment represents that boundary by a
nonrecursive helper. It needs no allocator, reset operation or public ABI.

## Experiment

Each of 16 requests prepares three partial applications and supplies them
together to an imported consumer. The sum after request n is the old sum
plus 2n + 7. Starting at 7 and counting down from 16 gives 382 before the
last batch and 391 after it. The ordinary path checks that sum. On a rare
save, the last request suspends with 391. Its handler resumes twice. The
first reply publishes the first callback, which adds 382 to 10. The second
reply selects the identity function. The combined result must be 402.
Cancellation returns 391 without invoking the continuation. A missing or
premature checkpoint therefore changes the result.

The shared control keeps the original callback live across suspension
and may return it. Reject frame placement of that callback in this shape.
The request variant ends the helper before pausing and constructs a fresh
partial only in the publishing arm. The arithmetic control spells out the
sum and uses the same publication rule. Each variant runs twice with
different names for the provider, consumer, driver and effect.

## Why this split is safe

For each request, substituting the same captured Nat into the same pure
addition gives the same function on every argument. No effectful argument
is reevaluated. The helper owns the three callback slots, the separately
compiled consumer retains none of them, and only the sum returns. All
three lifetimes end before a tail transfer, a checkpoint or a reply.
Each resumption gets the value of the accumulator through the ordinary
continuation mechanism. A published function has its own owned environment.
Cancellation needs no region cleanup because the helper has returned.

Keep ordinary ownership when the callee can store a callback, the captures
cannot be reproduced without replaying work or changing identity, or a
suspension could see a live frame address. The shared control illustrates
the last case. Moving the region boundary to the entire recursive walk
would lose the lifetime bound.

## Decision

Use the existing stack placement for bounded synchronous batches. Keep
automatic extraction experimental. This source-level split shows what an
optimizer could expose, but does not infer a region for arbitrary callbacks
or justify a general arena for unbounded workloads. Frame sizes below
count callback slots in LLVM IR. They exclude spills and the rest of the
machine stack.

## Stage 3 measurements

The separate-object probe on arm64 used the compiler from the CT-067
tree. Counts include handler setup and use the runtime's header-blocks
counter. The two ordinary blocks also occur in the arithmetic control.
No additional heap objects were needed for the 48 ordinary callbacks.

| Variant | Ordinary | Save | Cancel | Callback frame bytes |
|---|---:|---:|---:|---:|
| Shared across checkpoint | 50 | 53 | 53 | 0 |
| Bounded request | 2 | 6 | 5 | 120 |
| Arithmetic | 2 | 6 | 5 | 0 |

All three slots contain five 64-bit words each. The 120 bytes are reused
across requests. The extra managed object on save relative to cancellation
is consistent with allocating the escaped callback on the matching reply.
The test requires the request and arithmetic variants to agree on managed
object counts. It allows a future compiler to improve the shared variant.

Seed used 18, 23 and 23 managed blocks for the shared control. The
request and arithmetic forms both used 2, 8 and 7 respectively. Across
both frontends the original and renamed programs had identical counts
and left zero live managed objects.
