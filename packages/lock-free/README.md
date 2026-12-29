# Managed lock-free coordination

`lock-free/word` uses managed 64-bit atomic cells. Operations on an existing
cell use a bounded number of hardware atomics. The progress guarantee depends
on lock-free 64-bit operations on the target and excludes allocation, task
scheduling and memory reclamation.

An `Applied` result linearizes at its compare-and-swap. `AtLimit` describes
the initial load. `Contended` reports a failed strong compare-and-swap, so a
caller can back off, check cancellation or retry. No operation waits for a
specific thread to run.

* A counter ranges from zero through its inclusive limit. Updates return the
  previous count and use relaxed ordering. The count alone cannot publish data.
* A ready set coalesces repeated signals for each of 64 indices. One consumer
  may claim the lowest pending index or drain the whole mask. The release
  signal and acquire claim publish writes preceding the signal.
* A slot pool offers up to 64 exclusive indices, with release and acquire
  ordering on handoff. Release an index once, after its last use. The pool
  cannot detect a stale release after the same index has been acquired again.
  It manages availability only. The caller chooses storage for the slots.
* A single-slot mailbox carries the full U32 range. A successful send
  publishes a message with release ordering. A receive exchanges the slot
  with empty using acquire ordering. Sending into a full slot returns false,
  and receiving from an empty slot returns `None`. Neither operation waits.

The tests cover boundary values, two competing senders and receivers, and
a four-task race. The race
checks a full notification mask, the number of successful slot claims and
the sum of successful counter increments. The attempt budget follows from
the finite number of successful state changes in each phase.

## Single-producer, single-consumer ring

`lock-free/spsc` provides a managed bounded FIFO of U64 values. Pass a
nonzero U32 capacity to `ring`. Give the producer endpoint to one task and
the consumer endpoint to another. The API distinguishes those roles but
cannot enforce exclusive access to a copied endpoint. Concurrent use of
the same endpoint violates the queue contract. Transfer an endpoint to
another task only after synchronizing with its previous owner.

`offer` returns false on full. `poll` returns None on empty. Neither spins.
Each side owns its cursor and acquires the peer's cursor before accessing
the payload. The producer's release store publishes the pending word, and
the consumer's release store makes the slot reusable. A spare slot keeps
full and empty distinct at every wrap, including capacity one.

The array holds independently allocated managed atomic cells. This costs
one allocation per slot at construction and an extra indirection on access.
There is no cache-line separation guarantee for cursor allocations. The
boundary test covers zero capacity, one slot, overwrite rejection, repeated
wraparound and the full U64 payload range. The two-task benchmark checks
FIFO order for every message.

## Concurrent word map

`lock-free/word-map` maps U32 keys other than the maximum U32 to any U32
value. Choose a fixed capacity with `empty`. The table cannot grow or
delete keys. It uses the key modulo capacity and linear probing, so
clustered residues and high load factors can result in long scans.
`insert` reports `Added`, `Replaced old`, `Full` or `InvalidKey`. A full
table still accepts replacements. `lookup` returns None on a miss.

Each occupied slot holds a nonzero key tag and its payload in one managed
atomic word. An acquire load observes a snapshot of both parts. The first
release CAS on an empty slot publishes the pair. A losing writer examines
the winner's key before moving on. Keys never change, so subsequent
replacements can exchange the whole word and return the displaced value
without a retry loop. Every operation probes at most the table capacity.
A miss linearizes at the first empty slot or the last probe of a full
table. Insertion and replacement linearize at their successful RMW.
