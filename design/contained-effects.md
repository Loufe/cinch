# Which continuations can a handler suspend?

Consider a strict binding of a handled computation, followed by a suffix.

```
let y = handle body with literal in suffix y
```

The operation in `body` may be observable, abort, or capture and replay the
rest of that body. A separate question is whether it can capture `suffix`.
For a checked literal handler we already have two rows.

* The residual row describes body effects left over after handling.
* The handler row describes effects of the return and operation clauses.
  These clauses can invoke outer handlers, including one for the same label.

If both rows are closed and every label uses a non-yielding runtime
operation, the enclosing binding cannot suspend. This uses the existing
runtime row classifier. An open row, missing handler shape, or user effect
in either row keeps the generic binding. Building a literal constructs
closures. Evaluating an arbitrary expression to obtain a handler might
itself yield, so the rule requires a literal.

## Argument

Assume checked rows soundly bound outward control effects and the existing
prompt implementation handles operations according to its marker. An
outward yield needs either an unhandled operation from the body or a
yielding clause. The two row checks exclude these cases. A yield caught
by the inner prompt is consumed before returning to the binding. The
binding's outward yield branch is therefore unreachable. On a normal
return the original continuation invokes the suffix exactly once on the
owned result. Ordinary strict binding makes that same transfer, as does
passing the owned result to the next iteration on a direct loop backedge.
If evaluation never returns, neither path runs the suffix.

This is a manual argument. In particular it relies on the existing
runtime and ownership lowering. It permits no reordering, duplication or
deletion of IO, no change to dispatch or capture inside the prompt, and
no assumption about how many times a clause resumes. The general
`term-can-yield` predicate remains conservative for unrelated transforms.

## Regression

Run the `contained_effects` integration target on seed and Stage 3. The
imported relay calls a row-polymorphic callback. The callback prints A
before the operation and B after it. The caller prints C after handling.
The direct and once cases print ABC, abort prints AC, and two resumptions
print ABBC. Further calls exercise an open row, a shadowing handler, a
return clause invoking an outer operation, and three loop iterations.
The outer operation resumes with pending arithmetic, so losing the
enclosing suffix changes the answer. Stage 3 additionally checks the
call sites extending captured continuations in each named worker.

Stage 3 release IR with a separately built relay on Darwin arm64. Each pair
counts static calls to `cinch_ev_is_yielding` and `cinch_ev_yield_extend`
in the indicated caller, excluding helpers. The control was the compiler
at `17f39035`, including the pending imported partial-application change.
The candidate was built on `02256551`.

| Caller | Control | Contained handler |
| --- | --- | --- |
| Direct | 0 / 0 | 0 / 0 |
| Once | 4 / 1 | 2 / 0 |
| Zero | 5 / 1 | 3 / 0 |
| Twice | 5 / 1 | 3 / 0 |
| Loop worker | 3 / 1 | 2 / 0 |
| Open row | 4 / 1 | 4 / 1 |
| Outward return clause | 7 / 1 | 7 / 1 |

A removed extension site was on a cold path. The hot path loses the
corresponding guard and, for ordinary bindings, the call into the suffix
worker. The inner prompt remains, so this does not establish parity with
the direct program or a reduction in dynamic allocation.
