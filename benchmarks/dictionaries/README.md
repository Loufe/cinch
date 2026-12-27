# Dictionary specialization audit

Baseline `4c816d18e62cb31d48f46189916c0589c2b9cd80` on GitHub main.

| Requirement | Baseline implementation in compiler/cinch |
| --- | --- |
| Recursive static evidence | `partial-eval/online.cinch` checks instance types, actuals and the full argument spine, substitutes givens recursively and unfolds instance methods with sub-evidence. First-class uses of a non-leaf dictionary still trigger a conservative fallback. |
| Concrete types | `partial-eval/domain.cinch` accepts representation-closed user constructors, applications, tuples, arrows, rows and scoped polymorphism. `dict-spec.cinch` abstracts erased regions, including nested rigid regions. This is general across carriers, with exclusions for unresolved types and some dependent forms. |
| Direct recursion | The original pass builds a worker without givens and walks its body to redirect matching self calls. |
| Transitive and mutual recursion | The memo table can close cycles but only three whole-program scans run per invocation. A clone created on the last scan only gets self redirection. `partial-eval.cinch` invokes the pass again after one online round with fresh memo and name counter. Online unfolding can hide missed edges in small examples. |
| Demand | Concrete qualified global value uses request clones. Each scan visits all supplied definitions, including unrelated ones. There is no independent reachability analysis here. |

Eligibility also requires at least one instance, matching arity and a small body
(up to 220 Core nodes). Private types, value openings, instance methods,
usage arrows and only-quantifiers are excluded. The pass limits growth to
8 clones per base callee and 96 total per invocation. These are optimization
guards. Calls outside them must retain ordinary generic semantics.

## Native concurrency inventory

Paths below are relative to `packages/stdlib`. This is a source inventory,
without claims of progress guarantees beyond the implementations inspected.

* `effect/concurrent/atomic` supplies managed typed word cells, including
  numeric fetch-add, with separate monomorphic entry points. `prim/atomic`
  supplies raw-address operations with explicit alignment and Arm LSE variants.
* `engine/ring/spsc` has an aligned 64-byte envelope ring and mesh with
  explicit DMA lifetime. `engine/ring/disruptor` supports multiple producers
  and sequence gating. A broadcast sequencer has different delivery semantics
  from an MPMC queue with competing consumers.
* `effect/channel` provides bounded FIFO and rendezvous semantics using
  a mutex. `data/concurrent/hash-map` uses 64 MVar shards.
  `data/mutable/deque` is region-local. None establishes a corresponding
  general lock-free queue, concurrent word map or work-stealing deque.
* No matching general native lock-free FIFO/MPMC, mailbox, stack, stealing
  deque, bounded counter, ready set, slot pool, word/radix map or RCU snapshot
  module was located. Check recovered sources before rebuilding these.
* `benchmarks/engine` includes batched SPSC and `seed/tests` has pinned
  worker and leak tests. The 60-case comparison matrix was not found.
  Compare identical payloads, capacities, delivery, producer/consumer splits,
  ordering, contention, lifetime and retry policies before ranking libraries.
