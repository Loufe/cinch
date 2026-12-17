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
