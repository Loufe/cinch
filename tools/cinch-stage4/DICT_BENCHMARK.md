# Stage 4 dictionary dispatch

Reproduce the sweep on a Metal-capable Mac from the repository root.

```sh
CINCH_DICT_METAL_SWEEP=1 cargo test --release --manifest-path tools/cinch-stage4/Cargo.toml --lib -- stage4_tabled_dict_soa_simd_cycle_and_batch_gpu_or_cpu_parity --nocapture
```

The sweep requires a device. It calls Metal directly even below the dispatch
threshold, checks every result against the Rayon solver, and separately checks
which backend production dispatch selected. With an empty precompiled
metallib the driver compiles the shader source at runtime.

## Apple M5 Max, 17 December 2026

Each cell gives **CPU / Metal** in microseconds. Each of five runs
measured 11 warm calls per backend. The table shows the median of those five
medians, including dispatch, buffers and reading the answers.
Timings exclude initial pipeline compilation. Other builds shared the machine.
The measurements cover the batch solver alone.

| Queries | Repeated mix | Distinct missing | Distinct solved |
| ---: | ---: | ---: | ---: |
| 256 | 288 / 536 | 693 / 400 | 765 / 619 |
| 512 | 247 / 538 | 685 / 405 | 873 / 670 |
| 1,024 | 339 / 555 | 914 / 451 | 952 / 724 |
| 2,048 | 279 / 554 | 1,474 / 496 | 1,123 / 698 |
| 4,096 | 336 / 631 | 1,809 / 468 | 1,987 / 796 |
| 8,192 | 402 / 598 | 2,399 / 621 | 3,537 / 791 |
| 16,384 | 1,036 / 778 | 3,960 / 925 | 6,002 / 1,282 |
| 32,768 | 678 / 1,091 | 8,109 / 938 | 14,918 / 2,293 |
| 65,536 | 1,112 / 1,764 | 18,401 / 1,437 | 23,351 / 3,371 |

The repeated mix cycles through a solved 16-level diamond, a cycle and a
missing leaf. The distinct batches use a different argument per query against
the same diamond. For the solved batch the leaf accepts every argument.

Metal won both distinct workloads in all five runs at 1,024 and 2,048
queries. It won only three of five solved runs at 256 and four of five
missing runs at 512. The CPU won the repeated mix in four of five runs
at 2,048. Use these as workload-specific results on one machine.

## Dispatch policy

Try Metal at 2,048 queries or more when at least 32 of 64 evenly spaced
samples have distinct goal hashes. This gives launch overhead some headroom
and keeps highly repetitive batches on the CPU, where each chunk shares
a memo table. The sample only chooses a backend. Both paths preserve order.

Each GPU thread owns its answers. A thread that exceeds its stack or memo
capacity requests a CPU retry. A missing device or failed dispatch falls back
to the CPU. Rerun the sweep before tuning this heuristic for another device
or a substantially different mix of search depths.

## Probing finite answer domains

The seed and self-hosted frontends can join finite sets of instance heads
when one goal binds every unknown in the group. For example, each row of
`Permit a b` supplies both keys for looking up `Choose a` and `Choose b`.
This requires one membership test per projected goal, with no recursive
resolution inside the probe. The recursive Stage 4 crossover above applies
to a different workload.

Run the filter experiment on a Metal Mac from the repository root.

```sh
mkdir -p build
clang++ -O3 -std=c++17 -fobjc-arc -framework Metal -framework Foundation \
  tools/cinch-stage4/benchmarks/answer_join.mm -o build/answer_join
build/answer_join
```

The benchmark uses a prebuilt, half-full linear-probing table of synthetic
128-bit keys with 50% hits. It checks every result against a serial CPU loop
and a parallel CPU loop using 1,024-key chunks. Metal buffers are allocated
once per size. Timings include copying the table and queries, dispatch,
waiting and reading the answers. All three paths exclude extracting keys,
constructing the index, verifying type equality and checking evidence.
The production frontends use their own type representations and perform
the full checks. These numbers measure the proposed filter in isolation.

On an M5 Max on 17 December 2026, the median of ten runs of 15 warm trials
gave the following times in microseconds. Other compiler builds shared the
machine. A Metal win means Metal beat both CPU paths in the same run.

| Keys | Serial CPU | Parallel CPU | Metal | Metal wins |
| ---: | ---: | ---: | ---: | ---: |
| 16 | 0.2 | 0.9 | 201.4 | 0/10 |
| 32 | 0.3 | 0.7 | 166.2 | 0/10 |
| 64 | 0.6 | 0.9 | 164.7 | 0/10 |
| 128 | 1.1 | 1.4 | 159.5 | 0/10 |
| 256 | 1.7 | 1.8 | 156.7 | 0/10 |
| 512 | 2.9 | 2.9 | 157.0 | 0/10 |
| 1,024 | 7.5 | 6.5 | 166.0 | 0/10 |
| 2,048 | 15.8 | 18.6 | 163.8 | 0/10 |
| 4,096 | 43.9 | 33.3 | 181.5 | 0/10 |
| 8,192 | 91.7 | 56.0 | 187.3 | 0/10 |
| 16,384 | 189.3 | 111.0 | 225.9 | 0/10 |
| 32,768 | 419.5 | 167.0 | 257.4 | 1/10 |
| 65,536 | 940.4 | 283.7 | 323.6 | 2/10 |

Metal overtook the serial probe at 32,768 keys. The parallel probe had
a lower median than Metal even at 65,536 keys. Metal won two of the ten
runs at that size. The frontends retain query-local CPU indexes. Revisit
dispatch if real queries reach tens of thousands of candidates or if the
inputs already reside in GPU buffers.

## Frontend CPU joins

The seed reuses the dictionary index's 16-byte control groups (NEON,
SSE2 or the portable loop). When the argument patterns agree, each
worker reads an immutable slice of prehashed ground rows and checks full
argument equality on every hit. Other projections still need the unifier.
The first 32 rows can settle a dense tie before dispatch. The remaining
rows use at most four chunks when the smallest covering domain contains
at least 262,144 rows and the pool has multiple workers.

Run the production probe in both modes from the repository root.

```sh
for n in 2 4 8 18; do
  CINCH_DICT_JOIN_SWEEP=1 RAYON_NUM_THREADS=$n \
    cargo test --release --manifest-path seed/Cargo.toml --lib \
    join_probe_sweep -- --nocapture --test-threads 1
done
```

On the M5 Max on 17 December 2026, two prebuilt domains shared only the
last row. Each process alternated the modes and took 31 timed samples per
mode after two warmups. The table gives medians across five processes in
microseconds, including exact checks and result reduction. Index building,
inference and evidence checking are outside the timer.

| Rows | Serial, 4-worker pool | Parallel, 4-worker pool | Parallel wins across 2, 4, 8 and 18 workers |
| ---: | ---: | ---: | ---: |
| 4,096 | 15 | 31 | 0/20 |
| 16,384 | 63 | 70 | 1/20 |
| 32,768 | 130 | 187 | 0/20 |
| 65,536 | 276 | 294 | 3/20 |
| 131,072 | 697 | 729 | 12/20 |
| 262,144 | 1,545 | 862 | 20/20 |

Contention matters. In a separate heavily loaded sweep the parallel
probe won only 4 of 20 trials at 262,144 rows. The cutoff is a conservative
starting point for warm workers. This experiment measures probe cost alone.

Stage 3 performs more work per row, including unification and canonical
tree construction. It tries a 32-row prefix before distributing batches
of 128 on domains with at least 1,024 rows. The public `tabled_dict`
fixture checks zero, one and two shared rows through both compilers.
No end-to-end speedup or Metal crossover follows from the seed timings.
