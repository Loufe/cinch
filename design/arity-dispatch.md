# Guarded dispatch at mixed arity

[CT-030](https://github.com/iand675/cinch/issues/98) concerns an open set of
callbacks. A higher-order argument can reach a call through an independently
compiled module. Its function type alone does not establish how many
arguments the entry accepts at once. A binary worker and a unary factory
returning another function can have the same source type.

Previously one mismatched target could prevent direct entry for every
candidate. Keep the existing two-candidate budget before filtering. For an
open set, retain candidates that meet the exact call convention. Keep the
original indirect application as the final branch even for one survivor.
An empty selection leaves the original application alone. The closed-set
rules for exhaustive uncurrying are unchanged.

## Simulation argument

Let a closure have code C, filled count k and environment e, and let
the site supply n words. For a known eligible worker W of arity m the
guard compares C with W's application stub **and** k with the predicted
prefix length. The code match alone cannot distinguish two partials of
the same function. The compiler checks k + n = m before emitting the arm.

* On a hit, the ordinary stub would read exactly e and the n argument
  words and enter W once. The direct branch passes the same words to
  the worker using the existing ownership and representation checks.
  No remainder is applied and no partial needs to be built.
* On a miss, the application stub gets the original closure and arguments.
  This covers unknown imports, prefix growth and calls through a returned
  callback. The compiler needs no knowledge of the missed entry's layout
  beyond the common closure header.
* The original rewrite binds the head and nontrivial arguments once in
  evaluation order, before branching. The new selection runs only inside
  this rewrite. It neither commutes effects nor changes where the
  self-hosted compiler rejects an effectful application spine.

This argument relies on sound closure metadata and the existing call
lowering. It is not a machine-checked proof. Imported entries without
enough ABI information, fully unknown sets and wider argument layouts
remain on their existing paths. An open site pays a guard, and a miss
still pays generic dispatch. No new runtime layout or package field is
required.

## Regression

The arity_dispatch fixture sends a client function through a separate
provider that supplies its own binary operation. The client joins that
operation, a local binary worker and a unary factory. The manual version
splits off just the binary arm. Both exercise all three paths plus partial
application across observable IO. The seed planner test additionally
uses a single worker with multiple filled counts to check the guard.

## The fallback is a consumer too

When the supplied count exceeds a candidate's residual arity, the generic
stub consumes its result as a closure. This edge can be invisible in the
source. In the reproducer, a separate local use across IO made the
factory's result look eligible for a plain data representation. Applying
that data through a stub crashed the unmodified compiler's output. During
closure representation analysis both compilers now mark the immediate
return value of each known oversaturated target of a surviving indirect
call as needing the ordinary ABI, just as a direct over-application does.
This is conservative when some other consumer could accept plain data.
The rule relies on the target and return sets already known to analysis.
