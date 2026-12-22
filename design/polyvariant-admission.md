# Callback admission under code pressure

[CT-064](https://github.com/iand675/cinch/issues/132) concerns admission
to the partial evaluator's existing shape memo. On 82057a86 the first six
eligible shapes of a function family can exhaust its allowance. Later
requests still reuse an existing entry, but a frequently requested seventh
shape can miss every time.

## What costs money

A callback slot may stand for a large recursive function. Specializing it
copies the body, simplifies the copy and gives later optimization and code
generation another definition to process. Nested specialization can multiply
that work. A separate global cap bounds growth across families. The guards
against specializing changing counters serve a different purpose. A finite
set of callback targets with dynamic counters already admits finite loops.

Commit ce0fe033 raised the seed ceiling from four to six and introduced
six in the self-hosted evaluator. There is no six-way ABI constraint.
This change keeps that ceiling and the existing global ceilings (128
self-hosted, 256 seed). Other passes have separate budgets. In particular,
lambda-set specialization can still add four workers in this example.

## Rule and limits

Keep eager admission for the first four slots. For a new callback shape
on the original function in the last two slots, require a second request
in one round. Refining a previously admitted worker can still use either
slot on its first request. A fold with separate step and visit callbacks
can otherwise pay for an intermediate worker and still dispatch through
a closure in its loop. The closed callback test exercises both pure and
effectful instances together and checks their reachable loop bodies.
Both hard limits still apply to every refinement.

The signal for a new worker is static reuse. A single site might run a billion times and repeated sites might be
cold. Four and two are a heuristic, with no claim of optimality. Other shape
kinds retain their existing policy and can consume the remaining slots.

* The self-hosted evaluator remembers deferred keys during the existing
  walk. A second request can create the worker. The next round consults
  the memo before checking either limit and can redirect earlier sites.
  Reset the deferred set between rounds so the same site cannot vote twice
  just by surviving. A shape first seen in the final round may leave its
  first site generic. Temporary storage scales with distinct deferred keys.
* The seed already collects sites before rewriting. Count eligible callback
  keys there, then admit in the existing deterministic order. This includes
  the first site's capture projection. The compilers can choose different
  workers when several repeated shapes compete for the last slots.
* Both decisions use the existing callee, parameter position and shape key.
  The change neither broadens eligibility nor changes capture layout,
  self-call redirection or argument evaluation. A miss keeps the ordinary
  call with its optimized arguments. A hit uses the established strict
  argument and ownership handling. No new fact about an import is assumed.

## Regression

Run the polyvariant integration target through the seed and Stage 3.
The client wraps operations from a separately built module. Passing opaque
imports without local wrappers did not offer PE usable arities in the
baseline probe. The client deliberately supplies known local shapes.

In pressure, ten singletons precede two callbacks used three times each.
Two more singletons arrive after the second requests. Six PE loops survive,
including the repeated pair, and the late misses share a fallback. In
singletons, all fourteen shapes have one site and only four PE loops survive.
The tests repeat both with renamed operations and driver. They check
execution with leak detection in both compilers and inspect Stage 3 IR for
loop back edges, direct calls, distinct workers, reuse and fallback.
