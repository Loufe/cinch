# CT-209 · LLVM MemProf and the Stage 3 heap

**Keep LLVM MemProf off for the current Stage 3 client path.** On the heavy
worker-sharing fixture, Cinch counted up to a million header allocations.
The only symbolized allocation in the LLVM profile was 64 bytes in Rust
thread initialization. Feeding that profile back to LLVM produced zero
Cinch allocation hints and zero callsite annotations.

## Reproduction

Use x86-64 Linux, matching Clang, clang++, compiler-rt with MemProf,
llvm-profdata and llvm-objcopy (tested with Debian LLVM 20.1.8). Start
with a Stage 3 build. The first command prepares the separately compiled
provider and client. Skip it if those artifacts are already available.
Use a writable work directory and a matching bootstrap rlib as described
in `tooling/bench_shape_sharing.py`.

```sh
python3 tooling/bench_shape_sharing.py --stage build/bootstrap/stage3 \
    --case heavy --work build/shape-final
python3 tooling/bench_memory_llvm.py --stage build/bootstrap/stage3 \
    --shape build/shape-final > memory-llvm.json
```

The probe works in a temporary directory, records tool versions and input
hashes, and profiles only the client. The provider, driver, base object and
runtime archive retain their original code. The measured client IR SHA-256
was `3b182d3f58e880a1047d4a293a87c21880568796db8b394f5e3aa90b413eeb88`.

## Separating collection from matching

Each training executable uses `-O2 -g -fno-omit-frame-pointer
-fno-optimize-sibling-calls -fmemory-profile`, an ELF build ID and a
non-PIE link. The probe passes the exact training executable to both
`llvm-profdata show --memory` and `llvm-profdata merge` via
`--profiled-binary`. It compiles the original input again with
`-fmemory-profile-use`, inspects the optimized IR and captures LLVM's
`-memprof-print-match-info` output.

| Control | Symbolized allocations | Accesses | Bytes | Replay |
|---|---:|---:|---:|---|
| C malloc | 1,000 | 2,000 | 128,000 | One callsite, no allocation hint |
| C++ new[] | 1,000 | 2,000 | 128,000 | One callsite and a matched `"memprof"="notcold"` allocation |
| Same C++ without debug info | — | — | — | Merge failed with `no entries in callstack map after symbolization` |

Both positive controls made a volatile write and read per allocation.
The C result shows why counting callsite tags alone would overstate
success. The C++ replay demonstrates a functioning profile-use pipeline.

## Stage 3 results

The heavy loop allocates one 16-byte header-bearing block per step. The
probe checks each run against the fixture's independent checksum, verifies
zero leaks, and compares header counters with the instrumented training
run. It rotates plain, instrumented and replay binaries over nine samples
with allocation stats enabled and RC debugging disabled. Times cover
the loop, excluding startup and writing the profile.

| Steps | Cinch header bytes | MemProf stack offsets | Plain ns/step | Instrumented | Replay |
|---:|---:|---:|---:|---:|---:|
| 10,000 | 160,000 | 1 | 64.03 | 60.26 | 61.31 |
| 100,000 | 1,600,000 | 1 | 55.81 | 62.30 | 55.41 |
| 1,000,000 | 16,000,000 | 1 | 67.60 | 66.95 | 62.89 |

Every profile had the same observation of one allocation, zero instrumented
accesses and 64 bytes. LLVM repeats this record for the Rust inline frames.
The probe reports distinct count/access/size triples and raw stack-offset
counts to avoid summing those duplicates. The observed zeros cannot
establish coldness because the runtime archive was built separately.

Replay changed the executable's `.text` relative to plain compilation.
**Replaying the unrelated C malloc profile produced byte-identical
`.text` to the Cinch profile at all three counts.** The timing differences
cannot be credited to site-specific feedback. Runs also varied under
shared-host load. In a separate nine-sample sweep the million-step medians
were 59.12, 56.62 and 49.36 ns/step respectively.

## Where the information is lost

1. Clang inserted instrumentation (13 shadow-base loads in optimized
   client IR). Even with `-g` there were zero `!dbg` locations. Clang cannot
   recover missing source locations from this input. The no-debug control
   isolates the symbolization dependency.
2. The constructor helper in `compiler/cinch/runtime-ir/rc-decls.cinch`
   reads `CINCH_FAST_SOLE_HEAP_V2`, pops a block or advances a page cursor,
   and falls back to a runtime entry point. A system allocator interceptor
   cannot infer each logical block lifetime from backing allocations.
3. The controls demonstrate separate requirements for a symbolized stack
   and a recognized allocation call. Even the symbolized C malloc profile
   did not produce an allocation hint in this pipeline. A custom placement
   policy would also need a runtime consumer of those hints.

For site-level evidence, instrument successful logical allocations and their
matching final releases, including both helper fast paths and runtime
fallbacks. Correlate by stable source/worker identity and validate against
header-block counts across reuse and RC modes. Revisit LLVM integration
when a fixture can recover those sites and changing the training allocation
distribution changes attributable decisions relative to an unrelated profile.
This experiment covers this heap path and toolchain only.
