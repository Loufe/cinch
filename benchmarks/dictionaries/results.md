# Linux dictionary specialization measurements

Compared main `4c816d18e` with the compiler change in `8099e01ef`.
Regression test at `336d45dec`. Both compilers used the same pin,
LLVM/Clang 20.1.8, no PGO, and an AMD EPYC 9V74 VM with four CPUs of quota.
The candidate changes only the self-hosted optimizer. It replaces three
whole-program scans per invocation with a scan of the input followed by
batches of newly requested workers. Each batch contains only previously
unseen keys. Memo hits handle both self and mutual recursion, even after
the clone budget is exhausted. Separate name ranges avoid symbol collisions
when the second invocation sees new calls. The pass still takes the supplied
definitions as roots and keeps the existing eligibility and growth limits.

## Validation

* Both `tooling/bootstrap.sh --no-pgo -j 4 check` ladders passed all
  smokes, Stage 2–3 equality, interface consumption and changed-source
  behavior. The candidate also passed `tooling/module-build.sh --fixpoint`
  with 442 modules, plus compiler layout.
* The Rust seed passed all 855 library tests. On the seed and both
  self-hosted compilers, `region_rank2_spec` passed all five cases.
* The nested two-layer instance cycle returned 42 with no leaks on the seed
  and candidate. The same Stage 3 IR assertion fails on main at the edge
  from zeta to eta. Main emits six clones before generic dispatch resumes.
  The candidate emits all eight direct edges including the back edge.
* The unchanged `concurrency_primitives` suite remains red. Both Stage 3
  builds passed 1/4. The atomic fixture lacks an IO effect, the RWLock
  fixture uses an effectful let, and the phase-arena executable terminated
  without an exit code or diagnostics. On the seed, 2/4 passed. It rejected
  the atomic fixture for missing a cancellation checkpoint and the RWLock
  fixture for its effectful let. These failures are outside the measured
  benchmark programs.

| Stage 3 compiler metric | Main | Candidate |
|---|---:|---:|
| Executable bytes | 34,898,440 | 34,889,912 |
| Linked .text bytes | 19,969,326 | 19,962,190 |
| Module IR bytes | 255,490,492 | 255,428,837 |
| Stage 3 wall seconds | 642.6 | 616.0 |
| Stage 3 CPU seconds | 1,197.6 | 1,200.3 |
| Peak RSS GiB | 2.36 | 2.39 |

Both Stage 3 builds compiled 442 modules and reused 455 objects. The
ladders ran concurrently and earlier stages saw different cache hit rates.
Treat these as build observations only. Both ladders triggered telemetry
warnings against the repository's historical reference, including Stage 1
IR size, Stage 2 CPU and peak RSS. The full Stage 3 binary SHA-256 values
were `dbaa681e8293b813a65c0b32b4e2ef91a24441a1c77344899eaafb9d21fd48d0`
and `6ebd5ffa5ff6a5ed7fb5a45f1182fb1b32318faa0a1b0ba3cc023229db01101b`,
respectively. Each matched its own Stage 2 binary.
