# Guarded folds with a throwing filter

A consumer can branch on a result after the producer logs an element.
The producer state stays virtual across this branch. See the [underlying
invariant](codata-deforestation.md) and the [regression fixtures](../seed/tests/cinch/effect_fusion/).

## Case rule

Assume a virtual parameter equals the guarded factory applied to the
current state slots. Lower the scrutinee and each alternative under this
invariant. Keep their order, patterns and binding scopes. Abort the plan if
any use fails, including uses in arms never taken by a particular test.
Do not reorder tests or coalesce their effects.

By induction the lowered scrutinee evaluates once with the same effects
and result. Failure to return prevents entry into any arm. Otherwise
matching selects the same arm with the same bindings. Its lowered body has
the same behavior by the same invariant, reestablished at each recursive
step by the guarded transition rule. No path forces a transition just to
enter the case. The ordinary ownership pass still owns release of the
matched value. This argument assumes correct binder identities and
ownership lowering. It is a manual argument.

The test packs the logging operation, throwing predicate and transition in
a separate module. The predicate catches its own throw with `try-result`.
The compiler sees a normal call returning a sum. The fold writes a plus on
acceptance, stops at 3 or reports the error at 4, and writes a cleanup
marker after each run. Its exact output is `|1+23+|1+23+4!|`. No producer
call runs on empty input. Item 2 is rejected after logging. The lookahead
control explicitly asks for item 5 in the error arm and must print it.
Forcing outside a recursive argument currently prevents fusion. General
suspension, externally escaping throws and exception-safe resource
finalization are outside this result.

## Measurements

On Darwin arm64, use Stage 3 release IR with a separately built steps
object, Clang -O2 and leak checks. Instrument the imported advance call
in a separate diagnostic build. The previous loop, fused loop and direct
loop advance at [], [1, 2] and [1, 2, 3] respectively for the three inputs
in each program. The old loop takes five indirect call sites and 215 LLVM
lines. Fused and direct loop bodies are identical over 180 lines after
normalizing the worker suffix. Neither constructs stream nodes or uses
indirect calls. Whole-process allocations fall from 85 to 56 blocks on
the short test, matching direct traversal.

For timing, move the throw to 500001 and run the third fold with fuel
500001 and stop 500002. Write only the first item and its plus on each
nonempty run. Verify sum 125000249998 and output `|1+|1+!|`.
Alternate forward and reverse order, dropping two warmups per binary
and taking ten process times. Keep allocation and leak statistics in
separate runs.

| Version | Allocated blocks | Bytes | Median ms |
| --- | ---: | ---: | ---: |
| Before case traversal | 3,000,050 | 100,004,858 | 324.26 |
| Fused | 1,000,033 | 28,004,200 | 291.81 |
| Direct | 1,000,033 | 28,004,200 | 289.21 |

All runs leaked zero blocks. The imported predicate still pays for
producing results. The gain comes from eliminating the intermediate
stream. This supports enabling the rule within the existing worker budget.
