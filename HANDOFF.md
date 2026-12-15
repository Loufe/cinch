# Handoff (2026-12-15)

`main` is at `47764238` (cold 4-stage fixed point verified cleanly via `./tooling/bootstrap.sh check`, 0 Rust warnings across all 4 crates, `10 / 10` Stage 3 core parity suites passing: `meta_quote_capabilities`, `bv_kernel_conversions`, `task_capture`, `generics_deriving`, `default_methods`, `letrec`, `stm`, `pkg_postgres`, `pkg_cli`, and `family_layout_instances`).

This document tracks only genuinely open workstreams. Every lane works in its own `jws new <lane>` sibling workspace under `dasl-<lane>` (never editing `main` directly) and never bumps lockfiles or telemetry baselines inside feature lanes.

- **Process discipline on this machine:** keep `-j 2` max per parallel build/test lane, never `cargo test --tests`, never `pkill`, never `lldb`.

---

## 1. Termination Prover Campaign & Redundant-`#[diverges]` Warning

- **Goal:** Eliminate unnecessary `#[diverges]` annotations across `seed/prelude/` (currently 2,857 across 332 files) and `packages/` (476 across 32 files) by fixing compiler termination-checker deficiencies in both `seed/` and `compiler/`, and emit a compiler warning (`redundant-diverges`) when a function marked `#[diverges]` is actually proved terminating.
- **Compiler warning (`redundant-diverges`):**
  - Emit a non-fatal warning via `Checker::report("redundant-diverges", ...)` (and mirror in `compiler/` for Stage 3) when a `#[diverges]` definition and its local/top-level SCC are proved terminating (never warn when needed for an unproved SCC), honoring `#[deny-warnings]` and `#[allow(redundant-diverges)]`.
- **Termination-checker deficiencies to close (soundly, with positive + negative soundness tests, in both `seed/` and `compiler/`):**
  - Inequality exit guards (`ne-u64`, `ne-i64`, `/=`) and `let`-bound guard targets (`let q = ...; if ne-u64 q 0`).
  - Bit-shift and division strict descent (`wrapping-shr-u64 v k` for `k > 0`, `raw-div-u64 v d` for `d >= 2`, `nat-div`, `shr`).
  - Thin local/prelude arithmetic wrappers (`inc`, `dec`) and `let x = if c then a else b` branch-fact propagation (`repeat-double`).
  - Wrapped/guarded fixed-width loops (`le-i64 rem 0` / `wrapping-sub-i64 rem 1`, `lt-u64 i count` / `wrapping-add-u64 i 1`).
  - Additional completeness gaps from prior audits: `case`-result field refinements, pattern-bound integer sorts (`Ok n`), refined parameter facts not propagated, literal measure bounds with `let` (`#[decreases(20 - i)]`), same-name false cycles, mutual-recursion callee measures read in caller env.
- **Stdlib & package sweep:** Prioritize spawn-reachable modules and top-count files (`data/bytes-builder`, `data/vector`, `text/json`, `text/toml`, `text/yaml`, `text/flate`, `text/zstd`, `crypto/*`, `image/*`, `net/*`, `engine/*`, `packages/postgres`).

## 2. Base Library Slice 8 — Interface Importer Default & `base_cache.rs` Removal

- Complete [`design/interface-checking.md`](design/interface-checking.md) section 6.6:
  - Check programs against the base library's compiled interfaces (`base.o` + `build/package.cpk`) by default without reading, parsing, or checking raw prelude source.
  - Ensure all Slice 7/8 package and base artifact invariants hold (`base_artifact`, `interface_differential`, `package_link`, `instantiation_objects`, `pkg_postgres`, `pkg_cli`) and meet the performance bar (~1.8 s trivial `cinch run`, ~15 s cold base artifact build).
  - Delete the checker-snapshot cache (`seed/src/base_cache.rs` and `#[derive(Snap)]`).

## 3. Unmerged `lane/solver-relay` (`15dba32e` / `f2642e3d`)

Fix remaining soundness review findings, re-verify `refinement_call_arguments`, and pass an independent `reviewer` round before landing:
- `N1`: Handler label with rigid type parameter (`handler Put a` inside `handler Put Nat`) judged "cannot match"; treat label args mentioning a type param as "may match" (`z1-rigid-inner-writes`).
- `N2` / `R2`: Refinements observing buffer content (`{ r: Nat | rd0 b <= r }`), including nested in `Option`/`List`/user fields, misclassified as evidence-free in `ty_may_hold_evidence`, `field_free`, `local_may_hold_evidence` (`y3`, `y4`, `y6`–`y9`).
- `R1`: Evaluation origin attached only to `decide` instead of every call whose result may hold evidence (`u3`, `u4`).
- `P1`–`P3`: Record every arg's uses again at the call point after the last arg (`u5`, `u6`, `w4`, `w5`); date constructors after last field (`x1`); callee-made decision + tuple/arg writes (`u1`, `u2`); plus false refusals (`k1`, `k2`, `v3n`), erased/dictionary/partial-app/aliasing gaps, carrying actual formal identities through evidence carriers, and `Mut` controls alongside byte cases.

## 4. Whole-Base Probe, Verification Matrix & Stdlib/Corpus Tail

- **Whole-base probe:** Fix `net/http/v2/frame.h2-frame-header-pack-clears-rbit` (`checked POD source input requires retained field-carrier metadata`) so `cinch check build/probe/all.cinch` passes.
- **Verification matrix & doc examples:** Run and triage `interface_differential`, `base_artifact`, `base_cache`, `package_link`, `instantiation_objects`, `meta_derive`, `meta_compiler_builders`, `m1_3c_relational_pipeline`, `termination_regressions`, `refinement_call_arguments`, `proof_lean_verus`, and `website/scripts/verify-doc-examples.mjs`.
  - Known stale/retired fixtures & debt to clean up over time: `lib_csv_record` 0/8, `concurrent_stdlib` 3/10, `type_data_families` 8, `temporal_machine` 11, `model_fair_each` 4, `sct_termination` 3, doc blocks (`learn/03` 2 & 7, `reference/20` 4/5/11/14/16, `reference/23` 6/10/14, `20-foreign` 4/5, `state-machines` 19/20), Kafka concurrency `Var r` redesign (`kafka/client/group.cinch`, `network/cluster.cinch`, `connection.cinch`), corpus slice 2 (`concurrency`, `optimizer`, `codata`, `wasm`, `examples/gpu-pipeline`, `http-world-record`), `packages/cli` follow-ups (quoteRef error span, stderr writer, repeatable options, `--`, dependency commands, global options/env/completions), `lane/site-libref` regeneration, nullary `IO`, `nat-to-u64-clamped` consolidation, and old module names in `seed/src/`.
- **Additional task-capture audit:** Confirm `Concurrent e` sending obligation, re-check nested closures, erased/higher-order args, `%aff`, `run-blocking-or-abandon`, row-parameterized ADTs, `timeout`, `par-both-scope`, and ensure imported bases do not trust unvalidated one-shot flags.

## 5. Stage 3 Schema 12 Writer & Remaining Stage 3 Parity (Next Wave)

- **Interface writer schema 12:** Switch `compiler/cinch/interface.cinch` (`iface-schema-version` 10 -> 12) and `compiler/cinch/export.cinch` + bootstrap validator to emit schema 12 (`sealed`, `meta_*`, `open_variants`, `call_summary`, `item_sealed_fact`, Transparent bodies, class/instance admission), verify `bootstrap_interface`, and enable `--lowering-scope` / `--dependency-checking`.
- **Stage 3 base artifact & linking parity:** `base-artifact` switch in Stage 3 (drop `library-object-roots.json`, `linked_private_units`, Slice 2b instantiation objects, own `Tuple.N`/`<builtin>`, Linux `--gc-sections`, `tools/cinch-bootstrap` `bootstrap_tests.rs:619`).
- **Remaining Stage 3 language/tooling items:** Overloaded record field `HasField`, `Upgrade` instance / `meta/upgrades` evidence, `M1.4` meta CLI + LSP surface, open-data constructor existentials, `solver-relay` / termination parity, flat arena tables & `compiler/` self-dogfooding M5–M7, and the remaining Stage 3 full-matrix triage items in [`compiler/notes/stage3-suite-handoff.md`](compiler/notes/stage3-suite-handoff.md) (plus `syntax_sigil_identifiers` `CINCHPK1`/`CINCHPK4` package epoch mismatch).
