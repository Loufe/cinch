# Finite demand on an unbounded producer

[CT-108](https://github.com/iand675/cinch/issues/176) covers a recursive consumer
that reads observations, filters values, performs effects and stops early.
The compiler can pass just the producer's state around that loop. The producer
and consumer in the regression are local and the transition and filter are
separately compiled imports.

## Rule

After lifting, suppose a pure factory `P(s)` constructs a record of closures.
Each closure captures a subset or permutation of the parameters `s`. For
example, after projecting and invoking two of those closures we might have

```text
head(P(s)) = f(s)
rest(P(s)) = delay (\() -> P(g(s)))
```

The transformation introduces a worker satisfying
`W(s, a) = consume(P(s), a)`. Replace each immediate observation of the
consumer parameter by the corresponding lifted body with its actual captures.
In a saturated recursive call, replace `force(rest(xs))` by the arguments of
the delayed factory call and call the worker. Multiple state arguments occupy
the original argument position, in order. Keep the other arguments, branch
conditions, effects and their relative evaluation order. The worker takes
the original initial state expressions once, even if a field ignores them.

The invariant holds initially by construction. For one iteration, projecting
a known field and applying it to unit is beta reduction. Forcing a fresh pure
delay immediately evaluates its body once. The replacement computes exactly
that body's factory arguments at the force site, reestablishing the invariant
for the recursive call. An exit path executes no transition. Induction on
the demanded prefix gives the same return value and effect trace, including
early exits and skipped elements. No induction on the producer is needed.
This is a manual argument. Recognition, freshening and ownership lowering
remain compiler responsibilities.

## Boundaries

* Guardedness is checked before specialization. A productive component may
  rely on the guard for its outer cycle. Ordinary recursive helpers and mixed
  components still face termination checking. A recursive result inspected
  inside the delay does not supply the next observation layer.
* The optimizer checks the constructor tag, field positions, closure arities,
  parameter types and the identity of the next factory in typed Core. Only
  simple discardable state and unsaturated pure field initializers qualify.
  Substitution into the lifted body accepts a small binder-free expression
  grammar. The constructor and closures have no observable identity here.
* Any unrecognized use, including returning the remainder or storing it in
  another value, cancels the proposal. Missing definitions, changing producer
  layouts, unknown thunk bodies and exhausted specialization budgets retain
  ordinary execution. The pass neither unfolds arbitrary recursion nor
  assumes an effect handler's identity.
* Seed checks productivity and executes the fixtures. When closures escape,
  seed also marks their returned closures as escaping to preserve the generic
  calling convention. The new scalar replacement runs in the self-hosted
  optimizer.

## Regression

Run `cargo test --manifest-path seed/Cargo.toml --test observe_prefix` and
`tooling/run-stage-targets.sh --stage 3 observe_prefix`. The latter checks
residual IR as well as running the program. Both execute renamed variants.

| Fixture | Decision | Observable check |
| --- | --- | --- |
| scan | Fuse | Empty demand prints nothing. Explicit demand at 9 prints an alarm. The fold reads 1, 3, 5 and 7, filters out 5 and returns 11. Combined output is `!137`. |
| pair | Fuse | The first field needs one slot. The next step swaps two slots and advances one, producing 1, 4, 3, 6, 5 in order. |
| escape | Keep the remainder | After three advances, its caller can still read 7 and 9. |
| unguarded | Reject | Forcing the recursively produced tail inside its own delay consumes the guard. |

## Stage 3 measurement

For a direct control, change the first argument of `drive` to `Nat`, read it
directly, replace each `force xs.rest` with `advance xs`, and enter with
`drive s n 0`. Keep the same separately built `fixture/steps` object and
interface. In a separate diagnostic build, log the operand before each
call to the imported transition in the emitted client IR. Both short runs
advanced at 1, 3 and 5 only. This catches extra forcing even if its result
would have been discarded before printing the alarm.

For timing, remove that instrumentation, move the stop to 10,000,001 and
the alarm and both control inputs to 10,000,003, set fuel to 5,000,002,
and write accepted elements only when the element is 1. Check for output
`!1` and sum 25,000,009,999,996. On Darwin arm64, Stage 3 release IR linked
with Clang -O2 gave the following local results. Medians include process
startup across ten alternating pairs after two warmup pairs.

| Traversal | Observations in fold | Intermediate constructors | Whole-process allocation blocks | Median |
| --- | ---: | ---: | ---: | ---: |
| Guarded producer | 5,000,001 | 0 | 16 | 289.44 ms |
| Direct | 5,000,001 | 0 | 16 | 291.81 ms |

The 155-line LLVM loop bodies were identical after removing the worker
suffix from symbol names. Both leak checks reported zero live blocks.
The timing difference is within run-to-run variation.
