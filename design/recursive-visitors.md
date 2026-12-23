# Recursive visitors across an object boundary

A release client can request a portable body from a checked package when
it passes a known function to an import. The existing specialization pass
rechecks that body, closes its type and effect arguments, then specializes
the callback. A branching traversal can bind each child result before
calling the visitor. Previously, closing stopped at the first such binding.

## Decisions

The `visitors` integration suite builds `fixture/grove` as a separate
object, removes the source and compiles the client against the package
and object manifest. It repeats this with the module, traversals and
visitor formal renamed.

* In `descend`, both children receive the same visitor. Each of the two
  analyses and the edit gets a worker with two self calls. Its arguments
  are the initial result and the tree. Neither child dispatches through
  the generic application helper.
* In `vary`, the left child keeps the visitor. The right child may switch
  from counting nodes to scoring leaves. Its call goes to a worker that
  can receive the selected identity. The two flag values produce 7 and
  39. Redirecting both edges to the counting worker would return 7 twice.

## Why this is safe

Type substitution already traverses the let scheme, right-hand side and
body. Closing now accepts a monomorphic, unconstrained let only when both
sides close under the same substitution and evidence policy. It preserves
the binder ID, scheme and evaluation order. No computation is floated,
duplicated or dropped by this step. An unsupported child still rejects
the entire attempt. The existing self-call rule independently checks
saturation and the identity of the forwarded parameter at each call.

An inlined visitor binds borrowed formals. Retaining a stack-backed local
is a no-op, but releasing it can release its fields while another traversal
still needs them. Use the existing borrowed-argument evaluator in the
inline copy. It evaluates computed arguments in order and records owned
temporaries for release after the body. The caller retains its locals.
The test reads the original tree after the edit with RC debugging enabled.

Import visibility, rechecking, type closure, usage and clone limits are
unchanged. A missing portable body, an unresolved callback or an exhausted
budget can still leave a generic call. No specialization depends on the
names of tree constructors, visitors or modules. Captured environments
receive no new representation.

## Reproduction

Run `cargo test --test visitors` in `seed` for source semantics. Run
`tooling/run-stage-targets.sh --stage 3 visitors` at the repository root
for both source execution and the packed-object IR assertions. The latter
use ordinary release emission. The diagnostic stats path has different
import behavior.

The fixture counts seven nodes and scores the ordered tree as 154. The
edit writes `12+34++` in postorder, changes only the leaf 2 to 9, and
returns a tree scoring 224. Unchanged subtrees return `Keep`, so the
parent can reuse the original child. The three hand-written traversals
use the same callbacks and order. To compare them, replace the three
calls in the client with `hand-size tree`, `hand-rank tree` and
`hand-edit Keep tree`, keeping the validation and changing-child calls.

### Admission under specialization pressure

A single call site can supply a visitor to two child calls and to the
parent computation. Reserving both final slots for repeated call sites
alone left the effectful edit with three arguments and two generic applies.
Allow a first request through the reserve when the formal has more than
two uses. A linear fold with one invocation and one recursive forward
still needs another request for these slots. Both hard caps remain in force.

This is a profitability estimate. The self-hosted ownership counter takes
the maximum across alternatives and can stop counting early. The seed
counts syntactic uses, including exclusive alternatives. Either can
misestimate dynamic demand. The estimate only admits an otherwise eligible
clone. It supplies no evidence for ownership or self-call redirection.
