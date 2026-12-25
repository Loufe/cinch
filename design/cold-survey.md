# CT-210 · Cold paths in Stage 3 compiler units

## What the backend knows

The frontend accepts `#[cold]` as a function hint. In
`compiler/cinch/runtime-ir/post-pass.cinch`, `index-function-hints` records it
and `collect-inline-hints-decls` keeps the hinted definition out of the
Cinch inliner. The backend prints the LLVM function attribute in
`runtime-ir/array.cinch`. Separately, individual calls carry `cold`, for
example the fallback calls in inline byte accessors.

`runtime-ir/rc-decls.cinch` defines two static branch hints, 9999 to 1
and the reverse. Allocation helpers bias towards the fast path. Other
uses include tagged integer arithmetic, immediate versus boxed reference
counting, byte access checks and conditional release. A boxed operand can
be common in a particular instantiation. Treating every such branch as a
measured rare event would confuse the representation convention with
workload evidence.

Backend PGO is a separate input. `tools/cinch-bootstrap/src/module_build.rs`
keys backend objects by compiler flags and profile contents and permits
reuse of the frontend IR. A hash-verified `unit.ll` survey can describe
the frontend's evidence, but cannot establish execution frequencies or
rule out profile use later in compilation.

## Audit method

Run with LLVM 20 `opt` on PATH and an existing Stage 3 build.

```sh
python3 tooling/audit_cold.py --all-o2 --jobs 3 --stage build/bootstrap/stage3 > cold.json
```

The audit checks the exact set of `modules/*/unit.ll` paths and each
file's SHA-256 against `modules.json`, then pipes those bytes into
`opt` serially. The entry point `Main/main.ll`, library, runtime and
object shards are outside this population. Each repeated helper body
counts once per unit. Results describe IR before linker deduplication
and dead stripping.

A synthetic rare arm with five cold calls must yield one new helper.
For each successful transformation, the audit reconciles LLVM's split
remarks with new function names and checks the new helpers are cold.
It decodes quoted hexadecimal IR identifiers before comparing symbols.
Existing definitions that acquire `cold` are counted separately.
A failed transformation triggers independent input verification. The
audit retains errors and excludes failed outputs from extraction counts.

## LLVM 20.1.8 on x86-64 Linux

Stage 3 manifest SHA-256
`109e822b15db22e4ae54a25ef29b453e48e45e7110bb0bbddf1524f15901b521`.

| Static evidence | Count |
|---|---:|
| Verified unit hashes | 403 |
| Definitions | 97,604 |
| Definitions carrying cold | 0 |
| Direct calls with an explicit cold attribute | 13,151 in 330 units |
| Conditional branches | 183,771 |
| Weighted conditional branches | 29,961 (16.3%) |
| 9999 to 1 / 1 to 9999 | 22,273 / 7,688 |
| Function entry counts / profile summaries | 0 / 0 |
| Unreachable terminators | 30,244 |

All units contain weighted branches. In 20,032 cases the lower-weight
edge targets a label beginning with `boxed`, in 7,254 it targets `slow`,
and in 1,830 it targets `numeqslow`. These counts use labels after
removing trailing decimal digits. The 7,254 `slow` branches correspond
to 18 repeated helper edges per unit. The three most common direct
cold calls are `cinch_nat_add` (3,887), `cinch_nat_cmp` (3,223) and
`cinch_nat_sub` (2,531). Thirty additional textual mentions of
`!prof !` occur in constants containing compiler output fragments.
They are excluded from instruction counts.

**Standalone hotcoldsplit failed verification on one valid input.**
In the other 402 units, LLVM extracted 25 helpers across 17 units.
It marked 1,493 previously unmarked functions cold across 276 units,
including 252 with a `#tail` suffix. For example, the expression
emitter's `expression-inner#tail` acquired `cold minsize` as a whole.
A new cold attribute does not establish that a rare region was removed
from a hot caller.

The failure is reproducible with the following commands on the measured
build. The first verifies the input. The second reports a split of
`effect-kind-scope#tail` and a return-type mismatch at a `musttail` call
to `effect-type-scope#tail`.

```sh
ulimit -c 0
unit=build/bootstrap/stage3/modules/cinch__core__syntax/unit.ll
opt -passes=verify -disable-output "$unit"
opt -passes=hotcoldsplit -pass-remarks=hotcoldsplit -disable-output "$unit"
```

## Pass order

The second experiment compares `default<O2>` and
`default<O2>,hotcoldsplit` from identical input bytes. Eight selected
units cover parsing, reporting, type and Core syntax, and runtime IR
generation. They include the failing input and are not a random sample.

| Unit under cinch/ | Direct splits | Direct whole functions marked | Post-O2 splits |
|---|---:|---:|---:|
| ad | 0 | 4 | 0 |
| core/syntax | failed | failed | 3 |
| document | 0 | 1 | 0 |
| parse/token | 0 | 11 | 0 |
| report | 0 | 2 | 0 |
| runtime-ir/expr | 0 | 6 | 5 |
| runtime-ir/rc-decls | 0 | 0 | 0 |
| type/syntax | 0 | 6 | 28 |

All eight post-O2 outputs verified, with 36 new helpers and no newly
cold whole functions. The full repeat with `--all-o2` verified **403 of
403** after optimization. Among 74,138 definitions it added 538 helpers
in 84 modules and marked no existing function cold. This is specific to
the pass order tested. Keep standalone splitting disabled.

[Native experiments](cold-outlining.md) cover the effect of replacing
those 84 modules in a working Stage 3 compiler, and independently compare
feedback and outlining on source-removed client workloads.
