# Single-word coordination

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
