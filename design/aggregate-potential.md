# Aggregate allocation potential

[CT-196](https://github.com/iand675/cinch/issues/264) checks
`#[alloc("potential(rate,base)")]` on a Stage 3 definition. For a finite
first argument of size `n`, the assertion bounds the total number of
charged Core constructions across the call tree by `base + rate * n`.
Each saturated constructor with arguments and each nonempty tuple costs
one. The check includes strict intermediates even if a later optimization
can eliminate them. Nullary constructors cost zero.

Size counts non-nullary input nodes reached through fields declared with
the same nominal datatype at their head. An ordinary payload parameter
does not become a recursive edge when instantiated with a tree. Size
counts positions in the unfolded value, so two sibling fields pointing
to one physical object count the subtree twice. The bound assumes no
particular sharing or reuse behavior.

## Example

```cinch
data Tree
  | Empty: Tree
  | Leaf: Int -> Tree
  | Fork: Tree -> Tree -> Tree

#[alloc("potential(2,1)")]
mirror: Tree -> Tree
mirror Empty = Leaf 9
mirror (Leaf x) = Leaf x
mirror (Fork left right) = Fork (mirror right) (mirror left)
```

`Empty` has size zero and constructing its result requires a base of at
least one. The fork spends one construction locally and pays the base
of one for **each** child call. After applying the caller's base, the
fork needs two units of potential. Hence `potential(1,1)` fails, even
though each clause builds just one result cell.

## Proof rule

The checker in [infer/potential.cinch](../compiler/cinch/infer/potential.cinch)
tracks each input location by the sequence of field indices from the
root. Let aliases and as-patterns keep the same location. Matching a
non-nullary node opens that location once, including across repeated
matches. Each saturated self call must descend through its first argument
to a strict child or deeper descendant. On any one execution path the
subtrees passed to recursive calls must be pairwise disjoint. Passing
a child twice, or passing both a child and its ancestor, fails regardless
of the declared rate.

For each path, let `c` be the local construction count plus one base per
recursive call. Let `k` count distinct opened nodes outside every subtree
passed to recursion. By induction the recursive calls need at most their
bases plus the rate times their combined subtree sizes. Disjointness leaves
at least `k` nodes to fund the remaining work. It therefore suffices that
`c <= base + k * rate`. A path with `k = 0` must fit the base. Otherwise
the minimum rate for this proof is `ceil(max(c - base, 0) / k)`. The
diagnostic reports the maximum of these requirements for the given base.

Sequential expressions combine path costs and check for overlapping
subtrees. Exclusive alternatives keep separate paths, with the test or
scrutinee charged before either result. The checker drops a path when
another costs at least as much, opens a subset of its locations, and
spends a superset of its subtrees. Any conflict with future work remains
a conflict on that harder path. Incomparable paths can still grow
exponentially. The checker does not infer correlations between successive
tests, so some safe programs require a simpler case split.

## Scope

The proof supports pure direct recursion, ordinary pattern matching,
strict lets, conditionals and a small set of fixed machine operations.
Guards can retry another row after doing work and are rejected. The
checker also rejects unsupported effects, partial calls, opaque helpers,
indirect dispatch and unrecognized recursion. A callee's `alloc=once`
hint supplies no proof. The checker never assumes that observing a
resource bound proves the returned value correct.

The unit is a Core construction. The contract does not bound bytes,
stack depth, peak residency, runtime support costs or the final number of
allocator calls. Generated-code measurements and independent semantic
checks are needed to establish those properties.

## Paired Linux measurements

At 1,000,001 input nodes the producer alone allocated 1,000,001 headers.
Subtracting this control gave the following counts with Clang 20 and the
same provider objects for each compiler.

| Consumer | Checked expression | Additional headers |
| --- | --- | ---: |
| Branching and renamed | 2n + 1 | 2,000,003 |
| Sparse | n | 1,000,001 |
| Hidden intermediate | 3n + 1 | 3,000,004 |
| Wrong result | 2n + 1 | 2,000,003 |

The wrong result passes the bound and fails the independent value oracle.
All six native client objects, including the producer, were byte-identical
to their CT-214 baseline. Eight warm paired checks on the branching case
gave a median change of +0.9% with a wide interval (−10.4% to +8.2%).
These results establish no compile-time or execution speedup.
