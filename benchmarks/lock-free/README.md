# Word coordination benchmarks

Run on an otherwise idle Linux host with Clang, Rust and a bootstrapped Cinch
compiler. Supply a new output directory.

```sh
python3 benchmarks/lock-free/run.py build/bootstrap/stage3 /tmp/word-results
```

This first group contains 20 cases. Each operation runs on one shared cell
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
| Mailbox | Strong release CAS into an empty slot, then acquire exchange with zero | Message published |

For the counter and slot pool, a failed CAS ends that attempt. Every
mailbox attempt performs a receive, including after a failed send. Each
successful send publishes the same zero payload. We check that the combined
number received equals the combined number sent. The package tests check
distinct payloads and exclusive claims. These tests use no backoff or hidden
retries.
Counter totals must match the final state. A worker cannot signal twice
without a drain, so total drained bits must equal attempts. Empty pools and
duplicate returns fail the run. The separate package tests check all slot
indices. The references implement the same protocols with Rust and C++
standard atomics. Their results describe these protocols only. Queue,
deque and map library comparisons need separate workloads.

## SPSC comparison

`run_spsc.py` adds five capacities with one dedicated producer and one
dedicated consumer per queue. The Cinch endpoints run in scoped tasks.
The references run in native threads. All three send the same increasing
sequence of U64 values and check FIFO order inside the measured interval.
The final empty check runs after the join. Full and empty attempts retry
immediately. A transfer counts one delivered word. Wall time starts when
both roles arrive and ends when the last finishes.

The comparison uses [rtrb 0.3.6](https://crates.io/crates/rtrb/0.3.6)
and [Rigtorp SPSCQueue v2.0.1](https://github.com/rigtorp/SPSCQueue/tree/cd49c7cb430fbb298d981c1793c0d46348c4c9d5).
Supply unpacked sources. The runner records source and binary hashes,
uses Rust's default std feature and requires a C++20 compiler.

```sh
python3 benchmarks/lock-free/run_spsc.py build/bootstrap/stage3 /tmp/spsc-results \
    --rtrb /path/to/rtrb-0.3.6 --rigtorp /path/to/SPSCQueue/include
```

Usable capacities are 1, 8, 64, 1024 and 4096 words. Each language gets
one warmup and 21 measured trials per capacity in randomized blocks.
The managed Cinch implementation reads both cursors each attempt. The
reference implementations can cache the peer's cursor and use contiguous
payload storage. These are implementation differences included in the
measurement. The runner does not control CPU affinity.
