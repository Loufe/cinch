# A partial application across a strict sequence

[CT-022](https://github.com/iand675/cinch/issues/90) concerns a local
temporary. For a known two-argument worker the motivating equation is

```text
let f = worker a in                  let first = a in
let token = action in       ==>       let token = action in
let result = f b in                  let result = worker first b in
finish token result                  finish token result
```

The self-hosted compiler checks the imported entry's arity and
single-word ABI in the object table. The head has no type arguments,
the prefix spine is pure, and both the binding and worker are free of
polymorphic evidence or usage-arrow obligations relevant to this rule.
There must be a nonempty proper prefix and a single saturating use.
A strict let may contain that use in its right-hand side or its body.
Neither the other child nor any argument of the final application may
mention the local. A return, case split, nested function, handler or
further application outside the supported shape stops the search.

The prefix can run argument computations. Bind each nontrivial argument
once in order where the partial was created. Already evaluated local
values and trivial constants can be referenced directly. The intervening
lets still run before the suffix arguments. Until saturation the pure
worker spine only packs a closure, and the sole consumer immediately
opens it. Substituting these bound values for the captured slots gives
the same arguments at the same invocation point. The removed object
cannot be observed elsewhere. The argument assumes fresh Core binders,
sound object arities and ordinary ownership lowering after rewriting.
There is no new CPK field, calling convention or language primitive.

The `partial_prefix` tests compare the transformed and saturated workers,
including the IO trace between arguments. The ordinary path saves one
partial object and two generic applications. The two controls return a
partial from a branch and apply a factory's result, respectively. Both
retain generic code. Seed exercises behavior, order and leak checks.
Stage 3 also checks emitted worker IR and managed allocation counts for
the original and renamed programs.

## Through callback parameters (CT-023)

An eligible imported worker applied to fewer arguments than its object
arity is still a known target. Track its name and number of filled slots
in the existing lambda set. Continue treating the supplied values as
escaping. No body or return summary of the import is required to pack a
prefix. The normal parameter analysis propagates this fact through local
calls subject to the existing scope restrictions.

For a monomorphic callback local, require a nonempty closed set of
eligible targets. Every target must agree on the number of arguments
remaining before entry (object or definition arity less captured slots).
A pure proper prefix then cannot call any of those workers. Apply the
same strict single-use test as above before independently rewriting the
two calls. The combined application keeps the original callback as its
head. This leaves closure reads, dispatch limits and ABI checks to the
ordinary saturated call rewrite. Captures precede the bound prefix,
which precedes the final arguments. The callback stays live across
intervening effects. Initial capture construction can still allocate.

Unknown or mixed remaining arities, usage arrows, effectful prefixes,
escaping intermediates and uses beyond the first entry do not qualify.
In particular a factory may run when given the first argument even
though the callback type has two arrows. Its returned function must
survive the intervening effect. The uncurry corpus checks this case
and a pair of aliases returned to the caller.

## Raising through forwarding wrappers (CT-024)

Consider a local chain whose intermediate result is itself a function.

```text
consume f x = f x
relay f x = consume f x
let next = relay (worker a b) c in
let token = action in
finish token (next d)
```

At the call site, pass the final argument straight to the worker.
Evaluate a, b and c in order before the action, then d after it. Leave
the definitions and their calling conventions alone. This allows other
callers to retain the ordinary first-class result.

A forwarding summary records only the head of a pure, monomorphic,
eligible single-clause definition with a function result. The body must
apply a global to every parameter in order, or the first parameter to
all remaining parameters in order. Only variable patterns and uninstantiated
references qualify. For the latter form, substitute the actual callback
spine for the first parameter. Each step preserves evaluation order and
multiplicity. Require exact wrapper arities and stop after eight steps,
including cycles. Only a known imported worker with strictly more slots
than the accumulated arguments permits removing the intermediate calls.
This proves none of the eliminated applications enters the worker.
The same strict-use check as CT-022 requires exactly the missing number
of arguments at the final use.

The raising corpus compares two wrappers against a saturated worker.
Returning two aliases breaks the single-use condition. A factory with
the same arrow type but one fewer entry slot must enter before the
intervening IO. Both retain ordinary lowering, including independent
optimizations. Imported wrapper bodies without local summaries, argument
permutations, computed wrapper arguments and unknown callbacks fall back.
