# Specializing recursive calls with a checked simulation

## The optimization question

For a call to a recursive function, which parts of its arguments can we
reconstruct at the next entry? A function value may have the same code
on every trip even when its captures change. A constructor may keep its
tag while all of its fields change. Either fact can be useful on its own.

The [cursor example](../seed/tests/cinch/fold_loops/walk.cinch) has a
binary transition and three cursor fields. It imports no stream module.
At its call site we can propose a reconstruction function

    decode(acc, i, limit, n) =
        (advance counter, acc, Position i limit n)

The worker needs four runtime arguments. The fixed callback and the
constructor tag are properties of the entry point. The observable body,
in pseudocode, is

    loop(acc, i, limit, n)
        if i == limit then return acc
        write("x")
        goto loop(acc + i, i + 1, limit, n + 1)

The IO action stays after the limit check. Inlining exposes the result
constructor to the caller's case. Selecting that arm eliminates the tag
test. Replacing the next call by a worker entry eliminates the new
cursor. Tail lowering can now turn that call into a jump.

## What the current implementation establishes

The [self-hosted evaluator](../compiler/cinch/partial-eval/pipeline.cinch)
and [seed evaluator](../seed/src/simplify/pipeline.rs) try a bounded
specialization of a static prefix containing a partial application.
They inspect actual definitions and handle a constructor in the final
argument. They check the fixed arguments at recursive calls, keep strict
field computations in order, and can expand one terminal state when it
does not recur. The seed sees evidence passing and must also justify
following the direct continuation. Ordinary IO can qualify. A callback
that can suspend needs its handler and resumption path.

These restrictions describe a useful first implementation. A recursion
invariant should not depend on argument order. The next section proposes a more general search. The acceptance check
below already runs for the single-entry case.

## Infer entry invariants

Use a worklist over the mutually recursive definitions visible in the
current lowering scope. Keep a small number of versions per definition.
A version has a vector of argument facts, a reconstruction expression,
and a runtime parameter for each dynamic field. Types, effect rows,
usage and evidence instantiations must agree before facts are merged.

| Fact | What survives a join |
| --- | --- |
| Unreachable | The other incoming fact |
| Known scalar | The same literal, otherwise a dynamic value |
| Constructor with fields | An equal tag with fieldwise joins |
| Function with captures | The same code and saturation with capture-wise joins |
| Dynamic | A value of the original type |

When tags or targets differ, use separate versions if profitable or
forget that component. Use the existing [shape analysis](../compiler/cinch/partial-eval/spec.cinch)
for projections and captures. The [lambda-set analysis](../compiler/cinch/lambda-set/analysis.cinch)
already distinguishes closed, open and unknown sets. A singleton open
set still permits other targets. The current import direction runs from
lambda sets to partial evaluation, so share facts via a lower-level
contract or a later pass to avoid a module cycle.

1. Seed an entry from the actual call. Evaluate computed arguments once,
   in source order. Only duplicate values whose usage permits it.
2. Interpret the body with those facts. Reduce known cases and calls.
   Split on unknown predicates and keep their original evaluation points.
3. At each recursive edge, infer the next vector and find or create an
   entry. Record its dependency on the current version. When a join
   loses precision, invalidate and revisit every dependent decision.
4. Bound the depth, versions and emitted body size. Widen changing
   constants and growing constructor tails to dynamic fields. The
   existing partial evaluator has budgets of six clones per callee and
   128 total. Treat these as ceilings. Commit only profitable residual
   code after reaching a fixed point.

The [swapping example](../seed/tests/cinch/fold_loops/changing.cinch)
shows why independent sets of possible functions lose information.
The reachable pairs are (one, two) and (two, one). A pair of blocks
can call the correct function directly and jump to each other. Freezing
the first pair forever produces 5 instead of 6. The current test checks
the result on fallback. Two-block specialization is a proposed extension.

## Independently check the emitted worker

A profitability heuristic can propose a worker. For proof-backed
acceptance, a separate checker must read **both actual Core bodies**
and reconstruct a relation for each entry. The optimizer must never get
to supply both sides of the equality unchecked.

For each worker entry j let D_j rebuild its source arguments. Relate
worker state w to source state s when s equals D_j(w), up to a typed
renaming of fresh locals. Require the initial call to establish this
relation. Symbolically run both sides to their next observable boundary
and discharge every reachable path under the same branch facts.

| Boundary | Required evidence |
| --- | --- |
| Return | Equal result and no pending effects on either side |
| Effect | Same operation, payload and handler context, then related continuations for every reply |
| Recursive call | The source arguments equal D_k of the worker arguments for the selected successor k |
| Exception or suspension | Matching exit or resumption behavior, otherwise decline specialization |

Pure administrative reductions must terminate. A silent cycle cannot
count as a proof of return. A recursive proof may close only after
matching a source and worker transition. With these progress conditions,
induction preserves every finite observation prefix. A divergence-sensitive
simulation must also account for infinite silent execution. Keep resource
usage, linearity, representation, identity and cleanup checks separate
from equality of logical results. Changing the allocation of an observable
object is outside the proposed rule.

### What runs at compile time

The [Cinch validator](../compiler/cinch/partial-eval/simulation.cinch)
reads the candidate definition and the actual operands that replace
the call. It reconstructs the source arguments from the proposed fixed
prefix and optional constructor. When an initializer expands a factory,
the checker requires the factory to forward every strict operand once
in the original order. This matters even if the worker ignores a field.

For the step, replace each worker argument with a fresh variable. Start
the original body with the decoded variables and the worker with the
variables themselves. A separate lexical evaluator follows known
constructor cases, unfolds small definitions and records unknown calls
in order. Each call gets a distinct symbolic reply. A decision requires
the same predicate and two successful subproofs. A return must match a
return. A jump must match a jump after decoding. A terminal constructor
may discharge one extra source step only when that step cannot recur.

The checker uses the typed equality routine from Cinch's rewrite proof
checker, `rewrite-term-equal`, for the remaining terms. These obligations
are intentionally limited to structural equality. An algebraic identity
that would require additional reasoning declines the optimization.
The [seed checker](../seed/src/simplify/simulation.rs) checks the lowered
representation with Core equality, representation classes, and evidence
guards. Both reject unsupported terms and budget exhaustion.

The [Cinch mutation test](../compiler/programs/Run.LoopSimulation.cinch)
changes the entry, event order, selected reply and recursive argument
independently. The [Cinch proofs](../seed/tests/cinch/fold_loops/simulation.cinch)
use `grind` on a model of the local rules and a cursor step. The
[negative obligation](../seed/tests/cinch/fold_loops/wrong_order.cinch)
exchanges two events.

The trusted boundary includes the validator, typed Core, instantiation,
the primitive and constructor semantics, and evidence lowering. The
check starts after ordinary monomorphization and ends before further
partial evaluation, dead-code elimination and backend lowering. It
does not generate a kernel theorem about the interpreter or verify the
final machine code.

## Short-circuiting across container boundaries

A `Foldable` instance now supplies `fold-until`. Its callback receives the
accumulator and the next element in `to-list` order. `More` continues
with the new accumulator. `Halt` returns the supplied result and forbids
any further callback, even one whose result would be discarded. Empty
input returns the seed. Always returning `More` with a pure update must
agree with `foldl`.

A traversal of nested storage must preserve this distinction until the
outer boundary. A completed leaf passes control to its sibling, whereas
a halted leaf skips every remaining sibling and the tail buffer. The
`regroup` and `stop-skips-suffix` proofs in the
[segment laws](../seed/tests/cinch/lib_foldable/segment_laws.cinch)
establish these laws by structural induction over finite observations.
The seed compiler checks the induction proofs. The self-hosted compiler
checks the local congruence step with explicit premises. These proofs
do not establish that the storage cursor visits the right indices.
The [container test](../seed/tests/cinch/fold_loops/containers.cinch)
checks offsets, head, middle and tail paths with observable IO.

## Evidence shared by separately compiled workers

A dictionary projection is valid only when both sides agree on the
physical field for a logical method and its representation arguments.
The seed compiler checks that imported layouts agree on their shared
prefix, preserves that prefix and appends newly demanded variants.
It follows checked templates for demand collection even when a caller
cannot inline them. Both the caller and the instantiation cache use
the resulting layout. A method that closes over strict dictionary
values must also retain the ordered list of captured fields across
serialization. Losing a captured field changes the call arity.

## Removing a static method and callback

The [list comparison](../seed/tests/cinch/fold_loops/listcost.cinch)
uses a packaged instance and an input selected by IO in a second user
module. Whole-program compilation can request a checked method body.
Module compilation can still use the published dictionary entry.

The self-hosted compiler indexes delegates from checked instances.
It requires a closed unary instance with no context and only function
fields. A strict value field could diverge during dictionary construction.
The method must forward its parameters exactly once in order, and the
instantiated target must have the method's type, including its effects.
The seed instead exposes a bounded closure of checked templates to the
ordinary simplifier and uses its existing dictionary reduction.

For a saturated call with a fixed, closed callback, reconstruct the
source frame by inserting that callback in the omitted slot. Substitution
gives the same body on entry. A back edge passing that parameter unchanged
reconstructs the same frame at the next entry. A changed argument must
still call the general function. In typed curried Core the omitted arrow
and all preceding arrows must be pure and a result arrow must remain.
In lowered Core the worker has a fixed arity and must retain at least
one argument. Removing the slot requires shifting the surviving
parameter facts and the source projection along with the operands.

The [representation lemmas](../seed/tests/cinch/fold_loops/simulation.cinch)
prove injectivity and order preservation of the natural number tag and
the ordering of a large natural against a small one. These are arithmetic
facts over unbounded naturals. Code generation still relies on the target
width check and canonical representation. A boxed integer can be negative,
so the same ordering shortcut would be unsound for signed integers.
Neither the delegation check nor the representation lemmas certify the
complete LLVM emission path.

## Measure the residual code separately

[Loop tests](../seed/tests/fold_loops.rs) compare reachable worker
signatures, calls, comparisons, branches, and IO order with direct loops.
A buffer still has to build the list its client observes. Extra protocol
allocations and indirect calls are the avoidable costs. Equality of
traces alone says nothing about either cost, and matching instructions
in one target configuration does not establish a throughput bound.

## Composing consumers in a single traversal

The [prototype](../seed/tests/cinch/fold_loops/combinators.cinch) stores
an initial state, a transition with its full effect row and a pure
finalizer. State is explicit in the type. The interface borrows the
constant, result map and product operations from
[Control.Foldl](https://raw.githubusercontent.com/Gabriella439/foldl/master/src/Control/Foldl.hs).
A product runs two total transitions on the same input. It deliberately
leaves open what to do if just one consumer wants to halt.

Consider [sum and count](../seed/tests/cinch/fold_loops/combined.cinch).
Relate a source state and a pair of accumulators to three worker arguments.
On Skip, change only the source state. On Yield, run the left transition
and then the right one, each exactly once. If either aborts, propagate
that exit immediately. Otherwise the new pair reconstructs the state at
the recursive call. On Done, apply both finalizers and combine the answers.
Induction on the number of pulls gives agreement for finite runs, assuming
the one-step obligations hold. For effectful consumers, two separate
traversals would generally have a different trace.

The compiler can expose a case on a closed factory by evaluating a
bounded fragment of constructor applications, literals, known functions
and pattern bindings. It must account for *every* strict field, including
ones absent from the result. For example, the
[empty-input test](../seed/tests/cinch/fold_loops/composed.cinch)
still writes both initializer labels. A transitive external function
reference can use a checked local definition only at the matching
instantiation. The compiler commits the speculative case reduction only
when it can validate the resulting loop. At loop exit a known finalizer
can consume the separate fields directly.

The [product-yield lemma](../seed/tests/cinch/fold_loops/simulation.cinch)
checks the reconstruction implication under ordered events. It assumes
the field equation. The compiler separately checks the worker against
the exposed call. Factory evaluation and the later LLVM lowering remain
trusted compiler code. The comparison with a handwritten loop covers the
two-consumer example. Nested products, constants and result maps currently
have behavioral coverage only.

## Incremental output and cancellation

[Through](../seed/tests/cinch/fold_loops/incremental.cinch) accepts one
input at a time. A transition returns Done to cancel, Skip to retain
state without output, or Yield for a single output. Normal source
exhaustion calls the finalizer exactly once. It may produce one last
output. Its successor is Finished, so the next demand cannot reread EOF.
A consumer Halt bypasses both the source and finalizer. Source Skip
changes the cursor without feeding the transformer.

The [pair example](../seed/tests/cinch/fold_loops/pairs.cinch) reads
6, 5, a skip, 3, 2, 1 and EOF. It emits 65, 32 and 1. Its zero sentinel
is valid because the source emits only positive numbers. Compare the
[separate cancellation cases](../seed/tests/cinch/fold_loops/cancel.cinch)
for consumer Halt, feed Done and empty input. Multiple outputs per input
would need a draining state or a continuation.

## Which side should own the adapters?

The [comparison](../seed/tests/cinch/fold_loops/directions.cinch) runs
one source with two arrangements of the same operations. A pull adapter
changes the source. A [transducer](../seed/tests/cinch/fold_loops/transducers.cinch)
changes the reducer. In either arrangement each yield first maps the
input. A rejected item leaves the accumulator unchanged. An accepted
item runs the same consumer, including its decision to halt.

The test compares each generated cycle with the same direct loop,
including the three tagged comparisons and four IO sites. It checks
the trace separately to distinguish permutations with identical costs.
For this workload neither direction buys a cheaper loop. Keep both as
ways to express composition while evaluating richer protocols. This
experiment does not cover arbitrary nested streams or prove the complete
fusion property studied by [Kiselyov et al.](https://arxiv.org/abs/2412.15768).

## How much stack does a structural traversal need?

The [structural probe](../seed/tests/cinch/fold_loops/structural.cinch)
tests an accumulator walk, a list builder and an incrementing map on
100,000 elements. All three have reachable back edges. The map uses the
existing tail recursion modulo constructor lowering. A worker retains
the destination for the pending tail and fills it when the next result
becomes available. A proof must account for exclusive access to that
destination and its eventual initialization. See the [mechanized OCaml
proof](https://arxiv.org/abs/2411.19397) for a model of those obligations.
It does not certify Cinch's reference counting or reuse decisions.

For pending arithmetic the constructor order determines which side
of the result the accumulator represents. Write `z` for the terminal
literal and `e` for the identity of the checked operation.

| Original step | Worker invariant | Next accumulator | Empty result |
| --- | --- | --- | --- |
| `x <> f rest` | `W xs a = a <> f xs` | `a <> x` | `a <> z` |
| `f rest <> x` | `W xs a = f xs <> a` | `x <> a` | `z <> a` |

For the first row associativity turns `a <> (x <> f rest)` into
`(a <> x) <> f rest`. For the second row it turns
`(f rest <> x) <> a` into `f rest <> (x <> a)`. Both workers start
at `e`, so the respective entry laws use left and right identity.
Only when `z = e` can the empty arm simply return the accumulator.
No commutativity is required. Starting at `z` instead would move the
literal to the opposite end of the sequence.

The [Cinch laws](../packages/stdlib/data/nat.cinch) establish both
identities and associativity for mathematical Nat addition and
multiplication. The [simulation checks](../seed/tests/cinch/fold_loops/simulation.cinch)
exercise the induction steps. The seed checks the full [worker
laws](../seed/tests/cinch/lib_foldable/worker_laws.cinch) by induction on
the spine for arbitrary accumulators and terminal values in both orders. Each step applies the induction
hypothesis at the updated accumulator and closes the arithmetic with
`ring`. The four entry proofs instantiate the invariant at the identity.

The same file checks both traversal orders in the free monoid of
lists. Each operand and the terminal stand for arbitrary sequences of
tokens. The proof uses induction and the local associativity theorem for
concatenation. This detects a reversed step that a commutative arithmetic
proof could miss. It models order only. Reassociating actual list append
could introduce quadratic copying, so the compiler does not enable it.
Run `cargo test --manifest-path seed/Cargo.toml --test lib_foldable worker_laws`
for these proofs. The staged checker currently covers only the local
simulation lemmas. The compiler's recognition of those
premises and its handling of ownership remain trusted. The staged
[lowering](../compiler/cinch/runtime-ir/accumulator.cinch) checks the
imported method's total body for a single primitive on its original two
arguments. The [seed](../seed/src/simplify/accumulator.rs) requires the
actual primitive in Core, including a strict binding of the recursive
result. An opaque method call carries insufficient evidence. In particular a
`Semigroup` dictionary alone cannot establish totality and a law checked
on samples cannot justify reassociation for all inputs.

Both paths restrict the rewrite to a pure unary traversal, a literal
terminal value and a constructor with two strict fields. The recursive child
and arithmetic operand must be locals. The step cannot skip, repeat or
reorder an effect. Neither the algebra nor the proof promises equal
space usage for intermediate bignums. The regression checks a deep sum,
a product on a second datatype with the fields reversed, boxed values,
non-identity bases in both operand orders and nonassociative subtraction. General pending work
still requires either more laws or storage for continuations.

### Branching recursion and explicit frames

[Issue 44](https://github.com/iand675/cinch/issues/44) asks what to do
when both arguments to a strict operation are recursive calls. The
[tree experiment](../seed/tests/cinch/fold_loops/branching_tree.cinch)
writes the prospective lowering directly in Cinch. The compilers
already turn the resulting tail calls into jumps. They do not yet
derive the machine from `original`.

Start with `combine (original l) (original r)`. Following
[Danvy and Nielsen](https://tidsskrift.dk/brics/article/view/21684),
replace the two continuations with first-order frames. During the left
call, `AwaitLeft` holds the right subtree. During the right call,
`AwaitRight` holds the completed left result. Both point to the
remaining context. A completed result becomes a tip. The machine needs
one live frame per pending fork, including on a right spine. Neither
commutativity nor associativity is assumed.

The [transition proofs](../seed/tests/cinch/lib_foldable/branching_tree_laws.cinch)
use the very same tree and frame definitions as the executable. At any
state the answer is `plug k (original focus)`. Each transition preserves
this expression and removes one successor from
`cost focus (pending k)`. Each fork contributes three transitions,
one to descend, one to switch children and one to combine. The terminal
state returns the value of its tip. The seed checks the local equations.
The correspondence between those equations and the branches of the
executable is still by inspection. The source machine retains
`#[diverges]` because the termination checker does not infer that measure.

#### Space and time

The reference is an independent postorder traversal with a task stack
and a value stack. The runtime test checks reachable LLVM back edges,
the order-sensitive result, a 256 KiB stack limit, leak checks and
total allocation against the reference. The recursive source also
runs on the balanced tree. In a separate control run on Stage 3 the
recursive source exhausted the stack on the left spine (exit 73).

Local arm64 macOS results below use 100,000 forks in each skewed tree
and a full balanced tree of height 17. Peak pending frames are therefore
100,000 and 17 respectively. The byte counts are whole-process Cinch
heap counters, including input construction. Peak bytes include live
tree nodes, so they cannot be read as frame-only costs. Each cell gives
the machine then the reference. Time is the median paired ratio over
20 rounds after warm-up, alternating order. Timing includes startup and
input construction with allocation instrumentation off. Other builds
were running on this machine, so treat timings as exploratory.

| Frontend | Shape | Allocated MB | Peak live MB | Time ratio |
| --- | --- | ---: | ---: | ---: |
| Seed | Left | 4.00 / 8.00 | 4.00 / 5.60 | 0.806 |
| Seed | Right | 4.00 / 8.00 | 4.00 / 4.00 | 0.826 |
| Seed | Balanced | 5.25 / 10.49 | 5.25 / 5.25 | 0.797 |
| Stage 3 | Left | 10.40 / 15.20 | 6.40 / 8.00 | 0.863 |
| Stage 3 | Right | 10.40 / 15.20 | 6.40 / 8.00 | 0.854 |
| Stage 3 | Balanced | 13.63 / 19.93 | 5.25 / 5.25 | 0.829 |

Run with the selected frontend from the repository root.

```sh
cargo test --manifest-path seed/Cargo.toml --test fold_loops branching_tree -- --nocapture
cargo test --manifest-path seed/Cargo.toml --test fold_loops branching_tree_timings -- --ignored --nocapture
cargo test --manifest-path seed/Cargo.toml --test lib_foldable branching_tree
```

The last command checks the proofs with the seed. The current staged
checker cannot discharge all the constructor reductions (see
[#43](https://github.com/iand675/cinch/issues/43)).

A compiler pass should first restrict this to pure, strict, fully
applied binary folds with one use of each child in order. Keep the
existing linear cases on their cheaper paths. In particular, do not
make a balanced tree pay for frames unconditionally. The staged
recursive baseline allocated only 5.25 MB on that input.

#### Captured branches

The [effect test](../seed/tests/cinch/fold_loops/branching_tree_effects.cinch)
suspends at a combine with both frame kinds still live. The continuation
owns the remaining chain, including the unvisited sibling. Dropping it
must release that chain without visiting the sibling. The abort handler
returns the first request (1), which differs from the sibling request
(4) and normal completion (0).

For a multi-shot operation, each resumption needs the original chain.
Immutable frames may share tails under reference counting. Destructive
pop or reuse requires exclusive ownership, including any references
from the suspended continuation. The two resumed values 1 and 2 each
visit the sibling, which resumes with 5. The saved left value 3 gives
45 and 55, encoded in order as 4555. The recursive source and the frame
machine must both produce that result. This checks a concrete suspension
point. The pure transition equations alone do not license a compiler
rewrite across handlers.

The deep cases build 100,000 pending frames on a 256 KiB native stack.
One discards the unvisited siblings. The other resumes with 7 and 8,
adding 10 for each saved left result on each replay, yielding 2,000,015
in total. Both pass with RC and leak checks on the seed and Stage 3.

#### Repeated requests

Both compilers used to exhaust 256 KiB when each of 100,000 forks
requested a decision. Even with a tail-resuming handler, each normal
reply entered an outlined continuation that called the worker again.
The caller still had cleanup and a yield check waiting on its stack.

For a yielding bind followed by a saturated self call, the direct
continuation receives exactly the captured locals and the reply.
Substituting those values into its body exposes the tail edge. The
seed keeps that body on the ordinary branch for guarded tail lowering.
The staged emitter evaluates a plain case scrutinee once, keeps it
live through pattern matching, and computes all next arguments before
releasing the current roots. Fixed-size result and dispatch scratch
slots must be in the entry block. An `alloca` inside the loop can
grow the native stack even with no recursive calls.

The [resume-edge lemma](../seed/tests/cinch/fold_loops/simulation.cinch)
checks the local observation given equal callees and transferred
arguments. Abort returns through the existing cleanup. Capture retains
the original continuation, so each replay can reenter with its own
reply. The proof assumes those transfer premises. It does not verify
the LLVM emitter or the ownership implementation.

The regression uses an ordinary handler that returns `x` and resumes
as `k (a + 1)`. Starting at 7, the tree and a scalar countdown must
each return 100,007. The tree frames are still explicit in the source.
Automatic extraction from branching recursion and bounded stack for
arbitrarily nested non-tail resumptions remain open.

## From a guarded recursive call to a loop

The seed's evidence lowering can leave a test after every recursive call.
Write `G(v)` for the operation that reads the current yield status and
returns either the ordinary result or the zero sentinel. For a fixed
status, `G(G(v)) = G(v)`. The [guard-pass and guard-stop
lemmas](../seed/tests/cinch/fold_loops/simulation.cinch) check the two
implications, assuming the outcome of the first test and that zero
remains zero. The compiler must establish that both reads are the same
status operation with no intervening effect. A continuation installation
or a user handler between those reads invalidates that argument.

For a function `f`, specialize a worker `w = G ∘ f`. Keep the original
entry so an ordinary return on the first step stays unchanged. In a tail
position of `f`, replace `G(f(next))` by `w(next)`. In the corresponding
position of `w`, the pending outer guard would form `G(G(f(next)))`.
Idempotence reduces this to the same worker call. The other exits of
`w` retain the pending guard. No recursive call has to save that test on
the stack. This argument relies on the return sentinel ABI and on the
status read being independent of reference-count cleanup.

The seed budgets one guarded worker per eligible definition. A shared
six-worker limit used to let unrelated definitions exhaust the budget.
That left a handwritten ten-million-step loop growing the stack until
the runtime exited with status 73. The regression runs eight independent
throwing loops for 250,000 steps each.

A callback branch that produces a constructor without suspending can
continue directly. Its sibling still needs the old check, including the
capture path. A return from a copied callback must produce the sentinel
*locally* so the caller can install its continuation. Unconditionally
returning from the caller here would lose that continuation. The seed
declines this split for nested returns it cannot localize, handler frame
allocations and lexical jumps.

### Eliminating a guarded constructor across imports

When a callback test or a constructor field calls an opaque function,
the seed cannot remove the status read. It can still remove the packet.
For a fresh, immutable constructor consumed only by the normal case,
the [seed simplifier](../seed/src/simplify/closed_loop.rs) rewrites

```
let r = C(e1, e2) in
if normal() then case r of C(x, y) -> k(x, y) | ... else propagate()
```

to

```
let x = e1 in let y = e2 in
if normal() then k(x, y) else propagate()
```

The two strict bindings preserve evaluation order and multiplicity.
Only construction of an unobservable block moves past the status read.
The exceptional arm cannot observe the block because the only use is
the case scrutinee. The original handler propagation and capture code
remains in that arm. Only the matching case executes on ordinary return.
Each conditional arm is checked independently. Unmatched operations
retain the complete original guard. The separate-compilation regression
walks reachable LLVM branches including switch defaults and rejects
remaining producer or consumer calls, packets and indirect dispatch
on the ordinary cycle.

## Preserving the continuation of an uncommon operation

A handler can receive its computation through a delayed lambda. A closed
constructor packet can be opened there when every field is inert and
substitution removes every reference to the original pattern binders.
The worker still has to pass the same one-step simulation. Neither the
thunk nor the handler moves. In particular no callback runs when the
thunk is created.

For a strict binding in tail position, the staged emitter uses

```
let x = if p then a else b in k x
  = if p then (let x = a in k x) else (let x = b in k x)
```

The test runs once. Only one copy of the continuation is entered.
The [loop analysis](../compiler/cinch/runtime-ir/effect-loop.cinch)
requires a plain condition and exactly one plain branch to split. It
keeps the original continuation on the suspending side, which still
uses the ordinary evidence emitter. Only the ordinary side is split
further. This avoids building an exponential decision tree. A resumed
handler can call the continuation zero, one or several times.

The [continuation law](../seed/tests/cinch/lib_foldable/worker_laws.cinch)
proves the choice equation by cases on the Boolean, representing
computations as data. It establishes which continuation to select.
The emitter still has to preserve evaluation order, capture and ownership.

The [multishot test](../seed/tests/cinch/fold_loops/operation_let.cinch)
resumes twice in the middle of a traversal. The two resumed paths
produce 13 and 14. The [checked product](../seed/tests/cinch/fold_loops/product_checked.cinch)
would fail in both consumers on the last input. The first failure must
win. The staged regression checks both predicates, the producer bound
and the absence of handler calls, allocation and indirect dispatch
on the cycle.

## Reproducing the cost checks

Run the `fold_loops` target with the selected frontend. The optional
`paired_fold_timings` test uses one separately compiled native executable.
With the same frontend environment, run

```sh
cargo test --manifest-path seed/Cargo.toml --test fold_loops -- paired_fold_timings --ignored --nocapture
```

Each variant reads its mode at runtime and checks a ten-million-input
checksum. The test discards a warm-up round, rotates the starting position
and reverses alternate rounds. Divide each time by the reference time in
the same row before taking a median. Timings include process startup.
Both effectful pairs catch a throw on the last input and check its
payload. The checked product tests two consumers in order. Both would
throw on that input, so the first consumer's accumulated sum must win.
Each reference performs the corresponding checks in a handwritten loop.

On a local arm64 macOS run of the Stage 3 compiler, 20 measured rounds
gave the following ratios to the handwritten loops. The ranges are the
first and third quartiles of paired times.

| Variant | Reference | Stage 3 median | Stage 3 middle half | Rust seed median |
| --- | --- | ---: | ---: | ---: |
| Throwing fold | Checked loop | 0.887 | 0.849–0.907 | 1.209 |
| Checked product | Two checked accumulators | 0.976 | 0.952–1.026 | 4.142 |
| Product | Two accumulators | 0.989 | 0.960–1.023 | 0.979 |
| Pull | Map, filter, stop | 0.992 | 0.967–1.016 | 1.015 |
| Transducer | Map, filter, stop | 0.998 | 0.987–1.066 | 0.999 |

Each frontend uses its own compiled references. The Rust seed still
pays substantial overhead for both effectful cases. Four Stage 3
intervals include parity. The throwing fold ran faster in this sample.
These timings cover a long ordinary path followed by one throw.
They say little about frequent suspensions or multiple resumptions.

Before specialization looked inside the
comparison in the product arm, that variant ran at 41.1 times its
reference in the development compiler. The [smaller regression
case](../seed/tests/cinch/fold_loops/result_context.cinch) enforces the
three-argument worker even when the fold result is immediately compared.
The seed also runs the opaque module configuration for the original
comparison examples. Direct comparison checks across imports use the
whole-program dependency key, which permits reading checked bodies.
