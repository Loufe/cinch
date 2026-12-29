# Word coordination benchmarks

Run on an otherwise idle Linux host with Clang, Rust and a bootstrapped Cinch
compiler. Supply a new output directory.

```sh
python3 benchmarks/lock-free/run.py build/bootstrap/stage3 /tmp/word-results
```

This first group contains 15 cases. Each operation runs on one shared cell
with 1, 2 and 4 workers, and on private cells with 2 and 4 workers. A single
worker runs directly. Parallel variants use Cinch scoped tasks or native
threads. All implementations enter the same timed rendezvous. Each block
shuffles the three languages, with one warmup block before 21 measured
blocks. The default is one million attempts per worker. Output JSON keeps
both successful operations and elapsed nanoseconds for every trial.

| Case | One attempt | Success |
| --- | --- | --- |
| Bounded counter | Relaxed load, upper-bound check and one strong relaxed CAS | Increment committed |
| Ready set | Set the worker's bit with release fetch-or, then acquire exchange with zero | One notification consumed, counted across all drains |
| Slot pool | Relaxed load, one strong acquire CAS clearing the lowest free bit, release fetch-or on success | Acquired and returned one slot |

A failed CAS ends that attempt. These tests use no backoff or hidden retries.
Counter totals must match the final state. A worker cannot signal twice
without a drain, so total drained bits must equal attempts. Empty pools and
duplicate returns fail the run. The separate package tests check all slot
indices. The references implement the same protocols with Rust and C++
standard atomics. Their results describe these protocols only. Queue,
deque and map library comparisons need separate workloads.
