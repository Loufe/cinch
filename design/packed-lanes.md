# Four independent word operations

[CT-213](https://github.com/iand675/cinch/issues/281) concerns a pure
chunk with a scalar remainder. The compiler recognizes operations already
present on a straight-line path. It never advances another iteration to
fill a group. This leaves the program in control of the extent, the stop
test and the remainder. No mask authorizes a speculative read.

## From expressions to vectors

[lanes](../compiler/cinch/runtime-ir/lanes.cinch) accepts four adjacent
monomorphic U32 bindings at a time. It reads each expression against the
same incoming locals. Every binder must be fresh. No result can depend on
another member of the group. Leaves are raw locals or integer literals.
Only canonical two-argument U32 intrinsics for wrapping add, subtract,
multiply, bitwise XOR, bitwise AND and bitwise OR are eligible. Foreign overrides take precedence.
The checker rejects shifts, division, checked arithmetic, opaque calls and
effectful operations.

Transposing all four expression trees proves the operators and arities
match before emitting any instructions. The depth limit bounds search and
code growth. Each input is truncated to 32 bits and inserted in source
order. Vector arithmetic has no overflow flags. Zero extension on extraction
restores the scalar ABI. None of these words needs reference counting.

## From byte accesses to whole groups

[lane-memory](../compiler/cinch/runtime-ir/lane-memory.cinch) recognizes
four reads from one buffer, two interleaved groups of reads, or four writes
to one buffer. The inputs have to be available before the first operation.
The accesses must be discharged applications of the compiler's checked
byte intrinsics. Neither client names nor source-level aliases are part
of recognition.

A group has a fast path only if its offsets equal the first plus 0, 4, 8
and 12. For interleaved reads the second stream must use the same offsets.
The [byte access emitter](../compiler/cinch/runtime-ir/byte-access.cinch)
checks the full 16-byte range and applies the same null and write-kind
checks as an individual access. A valid range excludes wrapping offsets.
Loads use alignment one and freeze the payload. This uses the same native
byte order as the scalar workers.

If a check fails, the original scalar expressions run in order. The first
read of an interleaved pair may already have completed if the second
buffer fails its check. It is an in-range ordinary read. No store has been
performed. A store group checks everything before its only write, so an
invalid later offset still allows earlier scalar writes before a trap.
The pass skips grouped memory on concurrent and WebAssembly paths. Source
tracing suppresses both transformations.

Read groups never cross a store. Write groups never cross a read. No
disjointness assumption is needed for an in-place operation. A shifted
destination that changes the next word has a loop-carried dependence.
The interleaved load/load/store control retains the original order.

## Experimental controls

The [workload generator](../tooling/lane_workload.py) builds an opaque
extent provider separately, removes its source, then compiles the client.
The client computes `3*x + y` modulo 2³². Ten cases cover the scalar
loop, two spellings of the grouped loop, separate read streams, two
permutations, explicit SIMD through imported and local primitives, a
per-word observable visit, and the shifted recurrence.

The [driver](../tooling/data/lane-driver.c) times the kernel separately
from buffer setup and result comparison. It checks every output word,
unchanged prefix bytes and pointer identity. Python checks the result
length, checksum and number of visits. The guard replay instruments the
optimized unaligned accesses, enforces logical ranges and demands eight
bytes read and four written per processed word. Opaque visits and shifted
writes additionally constrain order. Every client runs 96 boundary cases
and another 96 instrumented cases with `--guard`. They include empty
buffers, all three nonzero remainders, odd offsets, truncation within a
group, equal inputs and two output alias modes.

The structural checks disable both LLVM vectorizers to distinguish
Cinch's decisions from downstream recombination. With the second and
third offsets permuted on just one side, only that side must stay scalar.
The explicit SIMD controls establish what handwritten code can achieve
when primitive bodies are visible and when they are separately compiled.

## Measurements and decision

Two client builds per compiler and 41 randomized pairs per size used
Clang 20 on x86-64 Linux, pinned to one logical CPU for resampling.
Both compilers used the same frozen library objects. Times are ns per
word. The final column is the median of within-pair changes, which can
differ from the ratio of the two medians.

| Loop | CT-212 at 1,048,577 | CT-213 at 1,048,577 | Paired change |
| --- | ---: | ---: | ---: |
| Scalar | 2.021 | 2.044 | +5.2% |
| Adjacent | 1.743 | 0.765 | −51.8% |
| Renamed | 1.251 | 0.621 | −50.8% |
| Separate reads | 2.281 | 0.957 | −58.1% |
| Permuted loads | 2.285 | 1.451 | −35.7% |
| Permuted stores | 1.626 | 1.215 | −29.7% |
| Imported SIMD | 1.718 | 1.692 | −1.1% |
| Local SIMD | 0.548 | 0.540 | −1.1% |
| Observable call | 11.514 | 12.010 | +1.2% |
| Interleaved recurrence | 2.505 | 2.446 | −0.3% |

The arithmetic-only trial saved 7.8% on adjacent and 8.2% on renamed.
Combining the byte checks and memory operations brought those savings to
54.5% and 60.2% in the next trial. The final compiler produced identical
IR and executables to the refactored trial for all 20 clients. Adjacent
saved 47.3% at 1,025 words and 54.7% at 65,537. Another 31 pairs at the
largest size saved 59.9% for adjacent, 50.2% for renamed and 53.8% for
separate reads. Absolute times varied with host load. The five unchanged
controls had byte-identical executables across compiler revisions.

Keep both transformations. Adjacent grows by 80 text bytes (5,250 to
5,330) and separate reads shrink by 176. At 257 words every case on both
sides allocated three buffer blocks and leaked none. The two comparisons
each passed 1,920 ordinary and 1,920 instrumented boundary checks.
The handwritten local SIMD control remains faster. Disabling LLVM's loop
and SLP vectorizers leaves two packed loads, two packed arithmetic
operations and a packed store in the adjacent worker. LLVM still matters.
Enabling its vectorizers saved another 48.2% against that disabled build
on adjacent. Separate reads produced identical binaries with either flag
setting. These measurements do not establish a speedup for arbitrary loops.

Stage 3 reached a fixed point after one convergence hop. Both compiler
binaries hashed to 3424c74848acd33c5b96a30101557102ba4955fbdad0b90b7c143fae07af3a04.
Smoke, interface and changed-source probes passed, as did six tests across
packed_lanes and stream_bundles. The full Stage 3 build used 410.3 s wall
time, 1,129.5 s CPU and 2.30 GiB peak RSS. CPU, peak RSS and the 91.6 MiB
IR archive exceeded historical warning thresholds. Those comparisons
span many changes and cannot attribute build cost to this pass alone.

### Reproduce

Set BASE to the fixed library stage and OLD and NEW to the saved stage
executables. Use a permitted CPU number for taskset.

```sh
tooling/bootstrap.sh --seed-stage3 "$OLD" -j 4 check
tooling/run-stage-targets.sh --stage 3 packed_lanes stream_bundles
python3 tooling/bench_lanes.py --stage "$BASE" --compiler "$NEW" \
  --baseline-compiler "$OLD" --work build/verified-all --builds 2 \
  --guard --require-fold --counts 1025 65537 1048577 --samples 9 --shuffle-seed 236
taskset -c 4 python3 tooling/resample_lanes.py build/verified-all \
  --counts 1025 65537 1048577 --samples 41 --seed 237
taskset -c 4 python3 tooling/resample_lanes.py build/verified-all \
  --counts 1048577 --samples 31 --seed 239 --case adjacent --case renamed \
  --case manual --case local --case scalar --case separate
```

For the backend comparison replace `--baseline-compiler "$OLD"` with
`--compare vectorizers`, change the output directory and use seeds 238
and 240 for the build and the 41-pair run respectively.
