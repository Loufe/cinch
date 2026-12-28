# A typed relational IR for Cinch

## Why introduce a relational IR?

**Design proposal · Compiler architecture**

Baseline [6988cb1c7](https://github.com/iand675/cinch/commit/6988cb1c73d4ef8973d9d22bd88a61997590bf23) · Builds on [Cinch-syntax Datalog](cinch-datalog.md)

A local list called `entries` once made a legal table rule look recursive. Renaming only the list made the error disappear. The dependency analyzer had drawn an edge to a table with the same spelling. The evaluator understood that the list was local. Both passes were looking at the same program and answering different questions about what it meant.

**Proposed decision.** Resolve relational references once, record the meaning of each operation in a typed intermediate representation (IR), and share it across dependency analysis, compile-time evaluation and runtime planning. Start by moving dependency extraction onto resolved references. Keep the existing execution paths while that first boundary is tested.

### What has already landed

| Change | Result on main |
| --- | --- |
| [#422 · Datalog](https://github.com/iand675/cinch/pull/422) | Ordinary Cinch syntax expresses tables, recursive queries, typed attributes and compile-time insertion. Static tables can carry indexes. |
| [#423 · Semantics](https://github.com/iand675/cinch/pull/423) | Separate builder recognition from planning. Preserve argument boundaries and field equality. Require stable table contents before emission. Keep source order when a rewrite lacks evidence. |
| [#424 · Bindings](https://github.com/iand675/cinch/pull/424) | Use defining modules and lexical scopes for graph construction and evaluation. Use declared and expected types to reconstruct records. |

### Why a further change is worthwhile

The fixes establish useful behavior. The [current query definition](../compiler/cinch/rel/types.cinch) still carries a general expression body, and several passes have to understand its binding forms. Each new syntactic form creates another opportunity for their interpretations to diverge.

The proposed boundary gives each decision an owner. Elaboration establishes meaning. Analysis establishes legality. Planning chooses an implementation. The first release would preserve the public language, library APIs and static table format. A new query language, a storage redesign and a wholesale compiler rewrite are outside this proposal.

### Decisions to make before optimizing

Which consumers observe row order? What evidence can an imported helper supply about the relations it reads? Which equality implementations are compatible with a static index? Keep the generic path available until the planner can answer these for the specific call.

## One query through the compiler

The following example uses two nominal types with the same fields. Two people commented on post 7. The program checks that the query counts two distinct authors.

```cinch
import data/query as query
import data/table (Open, Table, open)

data PostId = { id: Int } deriving (Eq)
data UserId = { id: Int } deriving (Eq)
data Comment = { post: PostId, author: UserId } deriving (Eq)

comments: Table Open Comment
comments = open

meta insert comments
  [ Comment { post = PostId { id = 7 }, author = UserId { id = 21 } }
  , Comment { post = PostId { id = 7 }, author = UserId { id = 34 } }
  ]

query authors-of: PostId -> query/Query UserId
authors-of post = do
  comment <- query/by (.post) post comments
  pure comment.author

main: Int
main =
  let authors = authors-of (PostId { id = 7 })
  in if query/count authors == 2 then 0 else 1
```

### The proposed logical plan

```text
$0 = parameter post                               PostId
%0 = scan @comments                               rows of Comment
%1 = restrict %0 where Comment.post equals $0      rows of Comment
%2 = project %1 through Comment.author             rows of UserId
```

The plan above is illustrative. The example itself ran on the self-hosted Stage 3 compiler. For post 7 the two projected values are `UserId 21` and `UserId 34`, written here in abbreviated form. Neither author can serve as the post argument simply because both types contain an integer field called `id`.

A renamed import of `data/query.by` should elaborate to the same restriction. A local function named `by` remains an ordinary call. This plan has one positive dependency on `comments`. The caller applies `count` after the query. No index is implied by the equality predicate.

## Compilation stages and their contracts

A derive rule can generate an instance that ordinary type checking needs. Requiring a fully checked program before running that rule would introduce a cycle. The compiler needs an early, restricted elaboration step for inputs to generation and a later check of the expanded program.

```text
Source declarations and imported interfaces
  -> resolve headers, binders and relational signatures
  -> elaborate the relations needed for generation
  -> check types, effects and dependencies for those rules
  -> evaluate strata and reify generated declarations
  -> resolve and check the expanded program
  -> plan checked runtime relations and lower to Cinch Core
```

| Stage | What the next stage may assume |
| --- | --- |
| Resolve declarations | Each visible occurrence identifies its owner or local binder. Missing and ambiguous references retain their source locations. |
| Elaborate operations | Each recognized operator has a declared meaning. Unknown helpers retain ordinary call semantics. Each scalar expression has an explicit scope. |
| Check a relational unit | Row and key types, equality evidence, effects and dependency summaries suffice for the requested execution mode. |
| Schedule and evaluate | Every required lower stratum has completed. Each recursive component has an accumulation rule and a convergence policy. |
| Reify and check again | Generated values have declared types and origins. The ordinary checker validates generated declarations and their uses. |
| Plan and lower | Each optimization records its prerequisites. Generic execution remains available for a valid query with no eligible specialization. |

### When information is missing

Keep unresolved type obligations in the elaboration result. A rule can wait for an earlier declaration if the dependency order permits it. If generation itself requires the missing fact, diagnose the dependency at the use site and show the cycle. Guessing a constructor from field names would turn a missing fact into an incorrect one.

For multiple rounds of generation, resolve new declarations and invalidate affected summaries before evaluating dependents. Preserve the existing checks on generated code, ownership, effects and proofs. A cached result must satisfy the same obligations.

## Identity and storage

**Incidental representation** is information that happens to be available, such as a printed spelling or field order, but cannot establish the identity a particular decision requires. A diagnostic can display a short name. A graph edge needs the declaration that name selected.

| Compiler question | Evidence to carry |
| --- | --- |
| Which table or query is this? | Resolved definition, including its owner, mapped to a typed local handle. |
| What does this variable denote? | A lexical binder ID or a resolved global reference. Qualified names retain their owners. |
| Which field is projected? | Declaring type and field identity, with the instantiated result type. |
| Are two recursive demands equal? | Query definition, relevant instantiation and ordered typed arguments. Compare values on hash collisions. |
| Are these rows equal? | The equality required by the operation. For structural records, compare corresponding fields independently of presentation order. |
| Is the cached definition still valid? | Stable interface identity, dependency versions and applicable check results. Rebuild local handles on import. |

### Two cases that a printed key cannot distinguish

The calls `labels "a|b" "c"` and `labels "a" "b|c"` both produce `a|b|c` if their arguments are joined with a bar. A worklist keyed that way silently loses reachable rows. The [regression program](../seed/tests/cinch/cinch_datalog/query_argument_identity.cinch) needs both calls in one solve. Structural keys preserve arity, argument order and value boundaries.

### Physical layout inside the compiler

Follow the [compiler storage design](compiler-soa-architecture.md). Reuse existing definition, type and symbol IDs. Add typed table, query, binder and expression handles only where they enforce a useful distinction. Keep handles local to their owning compilation.

Store operation tags, operand ranges, type IDs and scalar references in immutable columns. Keep source spans and explanations in separate columns keyed by the same node ID. Build expression children before parents. Represent recursion with a reference to a query definition, so cycles live in the dependency graph and the expression slab stays in post-order. Keep temporary worklists and remapping tables in phase-local storage.

## Dependencies and fixed points

A dependency edge points from a consumer to the relation it reads. Attach the source occurrence, the operation that determined the edge and its polarity. A diagnostic can then explain the path through a cycle, including the original import alias.

```text
unreachable  -- negative through none? -->  reachable
reachable    -- positive --------------->  edges
reachable    -- positive --------------->  reachable
```

Compute strongly connected components (SCCs) and schedule dependencies first. The positive self-edge permits recursive reachability. If `reachable` also depends on `unreachable`, the negative edge falls inside the component. Reject that cycle with `E-QUERY-STRATIFY` for queries or `E-META-STRATIFY` for compile-time rules.

### What happens when inputs grow?

| Operation | Condition for recursive evaluation |
| --- | --- |
| Union, projection, positive join | Adding rows preserves prior results under set inclusion when the scalar operations are stable. |
| Filter or helper call | Account for every relation the predicate or helper reads. A filter that tests absence can invalidate prior rows. |
| `none?`, `one`, `count`, grouping and collection | Treat as barriers under current rules. Evaluate the observed relation to completion in a lower stratum. |
| Lattice summary | Carry the ordering, identity and merge operation. A decreasing numerical minimum can represent increasing information under a reversed order. |

A wrapper around `none?` can conceal a negative edge. The proposed analysis propagates summaries through known callees and accounts for captured relations. If an opaque call could close a recursive cycle and its behavior cannot be established, explain the missing evidence. A plain positive edge would be unsound.

### Completion is a separate obligation

Monotonicity alone does not ensure finite convergence. The landed outer table loop requires a stable round. If rows are still being added at round 128, it reports `E-META-CONVERGENCE` and emits no partial table. A long finite chain can hit this limit. Recursive demand evaluation and runtime solvers have separate budgets. Each needs its own explicit completion or exhaustion result.

## Evaluation and physical planning

The checked representation should support a simple interpreter and an optimizing runtime path. Both consume the same operations, row identities, equality evidence and ordering obligations. Each backend can choose its own value layout.

### A small logical vocabulary

| Operation family | Information the IR retains |
| --- | --- |
| Scan, singleton, union | Source identity, element type and the applicable rules for duplicates and order. |
| Restrict, project, bind | Input expression, scalar expression or projection, introduced binder and captured references. |
| Query call | Target definition and argument slice. Recursive calls refer to a definition, never a rendered call string. |
| Aggregate, existence, negation | Operation kind, input, result type, dependency behavior and any ordering or merge evidence. |

The interpreter evaluates a stratum to completion and reifies its rows using the declared schema. For the example, `Comment.post` expects a `PostId` and `Comment.author` expects a `UserId`. The ordinary checker supplies the expected types for nested literals.

### Choosing a plan for the consumer

| Candidate | Eligibility and cost |
| --- | --- |
| Sequential scan | The reference path visits all n comments. It preserves the original evaluation order. |
| Indexed lookup | Requires a compatible index on the resolved field and matching equality and hash behavior. Expected work is proportional to one lookup plus candidate rows, including collision checks. |
| Fused first result | Only a consumer that requests the first row can qualify. Preserve ordering, emptiness, projection behavior and evaluation of the key exactly once. |

The example calls `count`. Stopping after the first match would return 1 instead of 2. Its nominal post key also needs suitable index support. The compiler may safely choose a scan even though the predicate is equality.

Today the [probe rewrite](../compiler/cinch/rel/plan.cinch) can select `by-index` for qualifying static probes and preserves surrounding expressions. Automatic first-result fusion remains future work. Likewise, a triangle shape alone cannot justify a solver that requires all three keys to share one ordered domain. The [heterogeneous triangle](../seed/tests/cinch/cinch_datalog/heterogeneous_triangle.cinch) must keep working.

## Migration in six increments

Move one responsibility per change. Run the existing and proposed paths on the same inputs during the transition. When their behavior agrees on the supported cases, remove the old decision path.

| Increment | Change and exit condition |
| --- | --- |
| **1. Resolve references** | Give table and query definitions stable owners and map lexical occurrences to binders. Replace repeated spelling lookups in graph construction. Alias and local-shadow tests pass. |
| **2. Elaborate operations** | Add a compact representation for scans, calls, projections and barriers. Compare old and new edge sets on the corpus. Retire syntax matching for the covered forms. |
| **3. Check recursion** | Derive edge polarity and summaries from operations. Keep Tarjan scheduling. Replace duplicate operator classifications. Explain accepted and rejected cycles at source spans. |
| **4. Evaluate and reify** | Move one form at a time onto the interpreter. Compare rows, refusal codes and types with the existing evaluator. Delete the old case after parity. |
| **5. Plan physical execution** | Make a scan the default. Migrate explicit index selection behind checked prerequisites. Enable additional rewrites individually after equivalence tests. |
| **6. Inspect and measure** | Expose logical plans, rejected alternatives and selected strategies. Benchmark realistic workloads before restoring fusion or join reordering. |

### First implementation PR

Start with the [resolver](../compiler/cinch/resolve.cinch), [relational types](../compiler/cinch/rel/types.cinch) and [edge extractor](../compiler/cinch/rel/stratify.cinch). Record the resolved reference for each relevant occurrence, including strict initializers, recursive groups, query parameters, patterns and sequential `do` bindings. Feed these references into the existing graph builder.

Compare edges by owner, destination, polarity and source occurrence. Investigate every difference. The evaluator, table layout, solver and optimizer should remain unchanged in this slice. Acceptance requires a smaller set of places that decide what a name means.

The self-hosted compiler owns the design. Keep the [Rust seed](../seed/src/rel_engine.rs) compatible with shared language behavior and bootstrap requirements. Its early scope currently covers direct imports. Test re-exports separately before claiming parity for that case.

## Verification and release criteria

The most useful regression tests vary one irrelevant detail while holding the intended computation fixed. Pair each with a control that changes meaning. This catches implementations that become so permissive that they lose real dependencies.

| Test | Required observation |
| --- | --- |
| [Local binder](../seed/tests/cinch/cinch_datalog/lexical_edges.cinch) and [strict initializer](../seed/tests/cinch/cinch_datalog/lexical_initializer.cinch) | Renaming the local list preserves results. A table read in its own shadowing initializer still creates a real edge. |
| [Imported definitions](../seed/tests/cinch/cinch_datalog/imported_relations.cinch) and [renamed calls](../seed/tests/cinch/cinch_datalog/renamed_relations.cinch) | Aliases preserve ownership. Two modules exporting the same member remain distinct. |
| [Renamed negation](../seed/tests/cinch/cinch_datalog/renamed_negative_cycle.cinch) and [ordinary count](../seed/tests/cinch/cinch_datalog/ordinary_count.cinch) | The alias retains its negative edge. The user function gains no aggregate behavior from its spelling. |
| [Nominal fields](../seed/tests/cinch/cinch_datalog/nominal_fields.cinch) and [reordered fields](../seed/tests/cinch/cinch_datalog/open_keyed_idempotent.cinch) | Same-shaped types remain distinct. Equivalent inserts remain idempotent. |
| [Finite chain](../seed/tests/cinch/cinch_datalog/meta_finite_chain.cinch) and [unbounded chain](../seed/tests/cinch/cinch_datalog/meta_unbounded_chain.cinch) | The first yields every reachable row. The second reports exhaustion without emitting partial results. |

### Differential testing to add

Run the same supported program through the interpreter, the generic runtime path and each eligible optimized plan. Compare typed results, multiplicity, observable order, diagnostics and effect traces. Normalize order only where the language permits it. Exercise empty inputs, duplicate keys, collisions, skewed joins and helpers that capture other relations.

Measure compilation time, peak memory, demand count, allocations and execution time against a recorded baseline. Structural demand lookup currently scans the worklist. Measure its growth before replacing it. The earlier bootstrap reported CPU and memory warnings, so existing correctness results establish no speedup.

### Evidence for the starting point

The [#424 tree](https://github.com/iand675/cinch/commit/43e0e2de5e4328a07e844c1c20543e4f05727d9c) passed 855 Rust library tests, 20 seed Datalog tests and 77 targeted Stage 3 tests with no reported leaks in the targeted runs. Bootstrap reached a Stage 2–3 fixed point and passed smoke, interface and changed-source checks. Repeat these checks for each relevant change. These results establish the starting point. Each new pass needs its own equivalence tests.
