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
