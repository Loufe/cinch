# Compiler module design & organization guide

This guide governs how code in `compiler/` is structured so per-module parallel builds (`tooling/module-build.sh`, Stages 2–3), Structure-of-Arrays (SoA) fused pass execution, function-level `parMap` / query-driven compilation, and incremental rebuilds stay fast, deterministic, and maintainable. See [../design/compiler-soa-architecture.md](../design/compiler-soa-architecture.md) for the complete SoA & arena-centric compiler specification.

## 1. The layering model (strict DAG, no inversions)

Modules are named by their relative path under `cinch/` (e.g. `cinch/runtime-ir/expr`) and belong to one of six layers. Imports may only point **strictly downward** (or within the same subsystem following an acyclic order):

| Layer | Purpose | Examples | Must NOT import |
| --- | --- | --- | --- |
| **L0: Foundation & SoA** | Spans, SoA columns/builders/pools (`cinch/soa/*`), JSON/bytes, canonical names, target profiles, diagnostics | `cinch/soa/*`, `cinch/packed-body`, `cinch/document`, `cinch/builtin/names`, `cinch/report`, `cinch/target`, `cinch/parallel`, `cinch/runtime-abi` | Parsers, type-checker, Core, solvers, backend |
| **L1: Surface & Syntax** | AST slabs, lexing, fixities, parsing, macro expansion, name resolution, interface loading | `cinch/ast*`, `cinch/parse/*`, `cinch/expand`, `cinch/resolve/*`, `cinch/load` | `Infer.*`, `RuntimeIr.*`, `Tv.*`, `PrimVerify` solvers |
| **L2: Type, Core & ANF Contracts** | **Pure data contracts, slab schemas & O(1) projections only** | `cinch/nominal`, `cinch/type/syntax`, `cinch/core/syntax`, `cinch/core/ops`, `cinch/anf/slab`, `cinch/prim-verify/types`, `cinch/foreign`, `cinch/layout`, `cinch/elaboration`, `cinch/lowering-scope` | `Parse.{Expr,Decl}`, `Type.Subst`, `Core.{Reduce,Bytes,Obligations}`, `Core.Grind.*`, `PrimVerify.Verify`, `Tv.*`, `Infer.*`, `RuntimeIr.*` |
| **L3: Analysis, Solvers & Mid-End Opts** | Independent passes over Core/TypePool/AnfSlab | `cinch/type/subst`, `cinch/core/{proof-scope,grind,reduce,bytes}`, `cinch/elaboration/verify`, `cinch/prim-verify/*`, `cinch/temporal-mc/*`, `cinch/anf/*`, `cinch/ownership`, `cinch/partial-eval/*`, `cinch/lambda-set/*`, `cinch/ad*`, `cinch/typing/*` | `Infer.*`, `Check`, `RuntimeIr.*`, `Pipeline.*` |
| **L4: Elaboration & Backends (PARALLEL!)** | Sibling lanes meeting only at L2 (`cinch/elaboration`, `cinch/anf/slab`) | **Lane A:** `cinch/infer/*` -> `cinch/check`<br>**Lane B:** `cinch/runtime-ir/*`, `cinch/stage4/*`, `cinch/export*`, `cinch/object`, `cinch/mutate`, `cinch/ir`, `cinch/stage-eval`<br>**Lane C:** `cinch/tv/*` (`verify-codegen`) | Lane B must NOT import Lane A; Lane A must NOT import Lane B or Lane C |
| **L5: Orchestration, Query DB & CLI** | Unwraps `CheckedProgram`, runs `cinch/query` / `--serve-workspace` / CLI | `cinch/query/*`, `cinch/pipeline/*`, `cinch/lsp`, `cinch/model-cli` | Nothing in L0–L4 may import L5 |

## 1b. Data-oriented SoA, arena, and machine-integer rules

1. **Authoritative SoA slabs, never throwaway sidecars:** Represent persistent IRs, symbol tables, and type graphs in post-order (`child < parent`) SoA columns (`ColBuilder idx a %1` during construction -> `FrozenCol idx a` once sealed) indexed by `#[repr(unboxed)]` `ArenaIndex` handles (`SymId`, `TypeId`, `DefId`, `NodeId`, `InstId`). Keep `CompactSpan` in a separate cold column so middle-end and backend passes never pull span data into L1 cache.
2. **Scoped bump arenas for pass scratch:** Allocate per-pass / per-SCC scratch state (`remap` arrays, abstract domains, worklists, solver nodes) inside scoped bump/phase arenas (`with-bump-allocator` / `arena-enter-phase`). Freeze only the compact output `FrozenCol` slab across phase boundaries so intermediate allocations drop in $O(1)$.
3. **Zero-`Nat` hot paths & proved machine-integer laws:** Never convert `U8`/`U16`/`U32`/`U64`/`I64` offsets to big-num `Nat` inside `Storable`, `PackedCol`, `FrozenCol`, bitsets, or inner loops—use `I64`/`U64` inline primitives and refined `*At` byte operations (`load-le32-at`, `load-le64-at`). Prove bit-packed `Represent` instances (`NodeHeader`, `OptIdx`) via `by bv_decide` (never unproved `signature *Laws` axioms), and prove machine-word / `ArenaIndex` loop termination via guard-synthesized or `#[decreases(...)]` measures instead of `#[diverges]`.
4. **Fused post-order & SCC passes:** Fuse bottom-up local fact extraction, erasure, and online simplification into single `0..N` linear loops over post-order slabs, and propagate interprocedural facts (LSS, borrows, ownership, tail groups, uniqueness) bottom-up over compact `PackedCol DefId Summary` structs per call-graph SCC rather than chaining whole-program recursive `CoreTerm` traversals.
5. **Split by domain, never by overflow:** Never park unrelated helpers in a neighboring file (`infer/temporal`, `runtime-ir/array`, `core/grind/simplex`) just because it has LOC headroom under 2,000 LOC. Name every module after the exact contract or pass it owns.

## 2. Decision rules for placing new code

When adding a new feature, pass, or helper, run through this checklist **before editing**:

1. **Is it a new compiler pass, check, optimization, or verification stage?**
   → Create a **new module** (`cinch/<subsystem>/<feature>.cinch`) instead of appending to an existing driver/monolith. Wire it in at the narrowest call site.
2. **Does another subsystem need a type, constant, or small predicate from this module?**
   → Move that type/constant into the subsystem's **contract module** (`cinch/core/syntax`, `cinch/*/types`, `cinch/builtin/names`, `cinch/elaboration`, `cinch/runtime-ir/discovery`, `cinch/runtime-ir/cache`) rather than adding a cross-subsystem import to an engine module.
3. **Will this edit push a module over 1,500 LOC (soft) or 2,000 LOC (hard)?**
   → Stop and extract a cohesive submodule first (ideally in a preparatory commit or cleanly separated in the same lane). Existing >2,000 LOC monoliths are ratcheted in `tools/cinch-tooling/src/layout.rs` so they cannot grow further.
4. **Does adding an import widen the module's transitive closure significantly?**
   → Check what you actually use from the imported module. If you only need 1–3 constants, a data type, or a small pure helper, extract a leaf contract rather than importing a heavy module.
5. **Am I tempted to import a top-level facade (`cinch/core`, `cinch/infer`, `cinch/runtime-ir`, `cinch/prim-verify`)?**
   → **Never** do this from inside `compiler/cinch/**/*.cinch`. Facades exist solely as backward-compatible entry points for external/rung programs (`compiler/programs/Run.*.cinch`). Always import the exact submodule directly.

## 3. Query-friendly, function-parallel & sound pass design

To keep intra-module `parMap`, `LoweringScope`, and Salsa-style `DefId` query memoization fast and sound:

- **Signature vs. body separation:** Checking a function body (`item_body_core`) must depend only on callee *signatures* (and explicitly `Transparent` `total`/`refine`/`spec`/`stage`/`machine` bodies), never on arbitrary sibling runtime bodies.
- **Proof, refinement & contract soundness:** Proof-bearing items (`proof`, `spec`, `law`, `rewrite`, `prim`, `machine`, `refines`, `contract`, `corec`) must expose `item_sealed_fact` (statement + seal status + trust receipt). All verification, refinement, ownership, `#[fip]`, and `#[alloc]` checks run strictly *before* `LoweringScope` optimizations.
- **Respect `LoweringScope`:** Never let defunctionalization, LSS/lambda-web devirtualization, polyvariant specialization, CPR/WW, or inlining cross a boundary forbidden by `LoweringScope` (`LoweringLocal` = single `DefId` uniform ABI; `LoweringModule` = opaque module exports; `LoweringWhole` = closed-world cross-module/package).
- **Per-item pure workers + deterministic merge:** Take an immutable, `Share`-safe read-only context + one item (or chunk), use item-local fresh IDs (renumbered deterministically during merge, as in `cinch/runtime-ir` renumbering and per-definition `Store` numbering), and merge outputs in canonical source/key order. Output must remain byte-identical for any `-j N`.
- **Span-insensitive identity:** Never embed raw byte offsets or line numbers into cached fingerprints or contract hashes (follow `cinch/incremental.strip-source-spans`) so comment/whitespace edits hit early cutoff.
- **Never couple global mutable state across functions:** Avoid threading a single sequential accumulator across all definitions in a module when a map-reduce (parallel worker + ordered fold) works.

## 4. Handling mutual recursion without recreating god-modules

Cinch modules must form an acyclic import DAG (`module_build` rejects cycles). When splitting a large module:

- **Keep small, tight mutual-recursion cores together** (e.g., `Parse.Expr`, `Infer.TypeConv`, `Infer.Expr` ≤ 2,600 LOC) rather than contorting them into unreadable indirection.
- **Break large cross-feature cycles via explicit hook records** (e.g., `EmitHooks` in `RuntimeIr.*` passing `emit-term` / `emit-call` / `request-demand`), so feature lowering passes (`Case`, `Handler`, `Trmc`, `Par`, `Array`, `Foreign`) live in independent parallel modules. Always verify hook-record splits with `tooling/bootstrap.sh --seed-stage3 auto check` and `bench-compiler` so closure devirtualization / PGO inlining leaves zero runtime regression.
- **Never resolve a cycle by merging two subsystems back into one file.** Find the data type or callback seam that breaks the cycle cleanly.

## 5. Import, export, and function-size hygiene

- **Explicit import lists:** Prefer `import cinch/foo (TypeA, fn-b)` across subsystem boundaries so accidental coupling is obvious in review and diffs.
- **Minimal exports:** Export only the module's public contract—keep internal helpers private so body-only edits preserve `iface_hash` and `delta` (giving downstream 100% cache hits in `module_build`).
- **Break up giant pattern-match / dispatch functions:** A single huge function (like an all-opcodes folder or giant AST encoder) inflates per-function LLVM IR (`max_fn_bytes` in `telemetry.json`) and hurts Clang parallelism and Stage 1 RSS. Dispatch to small per-family helper functions (e.g. arithmetic / bitwise / shift / compare / float).
- **Root pins:** When moving exported functions between modules, run `tooling/module-build.sh` and check `<out>/discovered-roots.json`; update `compiler/pins/module-object-roots.json` via `tooling/bootstrap.sh add-roots` if any new cross-module specialization roots are needed.

## 6. Verification before finishing a compiler lane

1. `tooling/check-compiler-layout.sh` — verifies layout, layer rules, no internal facade imports, and module size budgets.
2. `tooling/module-build.sh --fixpoint` — fast parallel per-module build + self-hosting fixed-point check.
3. `tooling/bootstrap.sh --seed-stage3 auto check` — full Stage 3 receipt/PGO/smoke parity check.
