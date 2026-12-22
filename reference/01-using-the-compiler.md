# Using the compiler

The `cinch` command-line driver compiles, checks, tests, and packages Cinch programs from a single binary. Use this reference when you need exact subcommands, flags, Core IR inspection, or build artifact layouts.

# Installation

Standalone nightly binaries for Linux (x86-64, ARM64) and Apple Silicon macOS are published on the [downloads page](/downloads/).

To build the seed compiler from source:

```sh
cargo build --manifest-path seed/Cargo.toml && \
  export PATH="$PWD/seed/target/debug:$PATH" && \
  cinch check examples/compiler/fib.cinch
```

Building from source requires Rust, `clang` 19 or newer on `PATH` (or via `CINCH_CLANG`), and `tree-sitter`. Native `build` and `run` commands compile the runtime crate (`seed/runtime`) on demand and link `libcinchruntime.a`, rebuilding automatically when runtime sources change.

# Commands

Every compile command takes one entry `.cinch` file. Imports resolve against sibling files beside the entry first, then `vendor/`, and finally the toolchain's `cinch/stdlib` package (overridable via `CINCH_STDLIB`).

The Stage 3 CLI organizes commands into **daily single-word verbs** and **two-level tool families** (`emit`, `verify`, `pkg`, `doc`, `meta`, `hotpatch`, `daemon`). Run `cinch --help` or `cinch help <command|-C|-V|-W|-Z>` for topic help.

## Daily commands

| Command | Purpose | Primary outputs |
| --- | --- | --- |
| `cinch check [-w\|--watch] [--lint] <file.cinch>` | Parse, typecheck, and verify obligations without emitting code (`--format sarif` emits SARIF 2.1.0; `--lint` runs lints alongside checking). | `build/` interfaces & manifest |
| `cinch build [-w\|--watch] <file.cinch> [-o out]` | Compile and link an executable, Wasm module, or `--shared` library (`--backend llvm\|fast`). | `<out>`, `<out>.ll`, `build/` artifacts |
| `cinch run [-w\|--watch] <file.cinch> [-- args...]` | Compile and run `<file.cinch>` in a temp directory, returning its exit code (`--backend llvm\|fast\|jit`). | `build/` artifacts (temp binary removed) |
| `cinch test [-w\|--watch] [--doc] [--mutate]` | Run `#[test]`, `#[property]`, derived tests, doctests (`--doc`), inline `meta test` checks, or mutation tests (`--mutate`). | Test report |
| `cinch bench` | Run statistical benchmarks. | Benchmark report |
| `cinch fmt [paths...] [--check] [--diff [<rev>]] [--stdin]` | Zero-config conventional Draft 0.3 source formatter with AST-equivalence verification. | Formatted `.cinch` files (or check status) |
| `cinch lint [paths...] [options]` | Run architectural (`deslop`), perf/runtime-hazard, boundary, idiom (`hlint`), and slop lints. | Diagnostics (`human`, `agent`, `json`, `sarif`) |
| `cinch fix [paths...] [qualify\|imports\|rename\|codemod]` | Apply compiler-verified lint fixes, symbol renames, import qualifications, and codemods. | Updated `.cinch` files |
| `cinch repl` | Start an interactive session (`:type` shows canonical quantifier order). | See [Chapter 26](26-repl.md) |

## Toolchains and introspection

| Command | Purpose | Primary outputs |
| --- | --- | --- |
| `cinch emit ir <file.cinch> [-o out.ll]` | Emit LLVM IR text (requires `main`; legacy alias: `cinch emit-ir`). | LLVM IR + `build/` artifacts |
| `cinch emit object <lib.cinch> <out.ll> <out.o> <out.abi>` | Emit a closed library object file (must not declare `main`; legacy alias: `cinch emit-object`). | `<out>.o`, `<out>.ll`, `<out>.abi.json` |
| `cinch emit core\|core-check\|core-diff ...` | Dump, verify, or diff Core IR artifacts (legacy alias: `cinch core emit\|verify\|diff`). | `build/<entry>.core` (or `-o`) |
| `cinch emit interfaces\|bodies <file.cinch> [-o out]` | Emit compiled module interfaces or lowered bodies. | `.cpk` / `.bodies` artifacts |
| `cinch emit cxx [build] <bindings.json> --out-dir <dir>` | Generate C++17 bindings or build native C++ exports / GDExtensions (legacy alias: `cinch cxx`). | Generated files and binaries |
| `cinch verify model inspect\|trace\|dot ...` | Inspect `machine` state spaces, trace deadlocks, or export Graphviz DOT (legacy alias: `cinch model`). | Stdout or `-o out.dot` |
| `cinch verify prims\|codegen\|proof-state\|mutate ...` | Run primitive verification, codegen translation validation, proof-goal inspection, or mutation verification (legacy aliases: `verify-prims`, `verify-codegen`, `proof-state`, `mutate --verify`). | Verification report |
| `cinch meta schema\|query\|inspect\|explain\|graph\|stats\|diff` | Inspect and query compile-time relational tables and rules. | Table/JSON/CSV/DOT output |
| `cinch doc build\|search\|lookup\|render ...` | Extract docs, render Markdown/HTML, search by type, or run doctests (`cinch test --doc`). | See [Chapter 28](28-documentation.md) |
| `cinch pkg add\|install\|info\|publish\|verify\|base-artifact` | Manage project dependencies, lockfiles, base artifacts, and registry releases. | See [Chapter 29](29-package-management.md) |
| `cinch hotpatch ...` | Inspect, verify, bundle, and roll back live-patchable modules. | See [Chapter 17](17-upgrades-and-temporal-contracts.md) |
| `cinch daemon start\|status\|ping\|stop [--socket <path>]` | Manage the resident incremental compiler server (legacy alias: `cinch --serve`). | Daemon status |
| `cinch lsp` | Run the Language Server Protocol daemon over stdio (including `textDocument/formatting`). | See [Chapter 27](27-language-server.md) |
| `cinch iface dump <file.cpk> --json` | Inspect a packed `.cpk` module interface as JSON. | JSON on stdout |
| `cinch jit ...` | Execute via LLVM ORC LLJIT (seed compiler with `--features jit`). | None on disk |

Running `cinch` with no arguments or an unknown subcommand prints usage to stderr and exits `2` (`--help`/`-h` and `cinch help <topic>` print help and exit `0`). Legacy flat subcommands (`emit-ir`, `emit-object`, `core emit`, `model`, `watch`, `verify-prims`, `verify-codegen`, `proof-state`, `cxx`, `--serve`) remain accepted as silent aliases for scripts and bootstrap compatibility.

Without `-o`, `build` and `emit object` name outputs after the entry file stem (for example, `main.cinch` produces `main` and `main.ll`) and always place `build/` beside the entry source. Single-file commands such as `cinch run hello.cinch` derive the module name from the filename automatically without a module header.

Commands that produce executables (`build` without `--shared`, `emit ir`, and `run`) require a `main` entry point. Library commands (`check` and `emit object`) do not, and `emit object` rejects modules that define an entry point.

During production builds, the compiler also rejects test-only mock wrappers, applies configured instrumentation wrappers, and finalizes extensible data types across linked packages (see [Chapter 14](14-staging-and-macros.md)).

## Formatting (`cinch fmt`)

`cinch fmt` is Cinch's zero-config conventional formatter for Draft 0.3 source files. It parses each file, renders canonical 2-space layout, leading-comma lists, aligned `|` constructor bars, grouped imports, and preserved comments, and **re-parses** its output to verify structural AST equivalence (`E-FMT-AST-DRIFT`) before writing any bytes.

```sh
cinch fmt                        # format all .cinch files in the project
cinch fmt src/main.cinch         # format specific files or directories
cinch fmt --check                # exit 1 if any file would change (CI mode)
cinch fmt --diff                 # format only git-modified .cinch files
cinch fmt --diff origin/main     # format .cinch files changed since a git ref
cinch fmt --stdin --assume-filename src/main.cinch < src/main.cinch
```

Opt out of formatting for hand-aligned tables or DSL blocks with `-- cinch-fmt: off` / `-- cinch-fmt: on` comments or a `#[fmt-skip]` attribute on a declaration. The same formatter powers `textDocument/formatting` in `cinch lsp`.

## Linting (`cinch lint`)

`cinch lint` runs Cinch's built-in static analysis packs on Stage 3 source and elaborated IR:

| Pack | Focus | Examples |
| --- | --- | --- |
| `arch` | Architectural hygiene & layering (deslop) | Oversized functions/files (`L-ARCH-BIG-FN`, `L-ARCH-BIG-FILE`), duplicate function bodies, dead/unused declarations, `#![module-scc("...")]` layer violations, unquoted SQL string concatenation |
| `perf` | Runtime & algorithmic hazards | Unbounded recursion/allocation patterns, `O(n²)` list appends in loops, N+1 query/I/O loops, unguarded retries |
| `idiom` | Functional & Haskell-style idioms (`hlint`) | Redundant `case`/`if`/`do`/lambda/brackets, boolean simplifications, `map`/`filter`/`fold` fusion suggestions, `Option`/`Result` combinator rewrites, house-style `|>` vs `$` checks |
| `slop` | AI-slop & defensive-coding guardrails | No-op wrappers, tautological assertions, swallowed errors, empty/redundant catch-all fallbacks, unrequested stubs |

```sh
cinch lint                                     # lint the workspace
cinch lint src/ --only arch,idiom              # run selected packs
cinch lint --ignore L-IDIOM-USE-PIPELINE       # skip specific rules
cinch lint -D arch -W idiom -A L-SLOP-COMMENT  # override severities on CLI
cinch lint --format sarif                      # human (default), agent, json, or sarif
cinch lint --baseline .cinch-lint.baseline     # report only findings not in baseline
cinch lint --update-baseline                   # refresh baseline snapshot
cinch lint --ratchet                           # fail if baseline counts grow; shrink when fixed
cinch lint --diff origin/main                  # lint only files changed since ref
cinch check --lint src/main.cinch              # run lints inline during typechecking
```

House-style preferences (such as `|>` vs `$` pipeline style) can be configured in `cinch.toml` under `[lints.style]`. Suppress individual findings with `#[allow(L-...)]` (or `#![allow(...)]` at module scope); rules marked non-suppressible reject `#[allow(...)]` with `E-LINT-FORBIDDEN-ALLOW`.

## Automated fixes and codemods (`cinch fix`)

`cinch fix` applies compiler-verified edits, re-checking each change before writing to disk:

```sh
cinch fix [paths...] [--dry-run] [--suggested] [--rule <code|pack>] [--strict]
cinch fix rename --module data/option --from from-option --to from [--kind fn] [--owner T] [--dry-run]
cinch fix qualify --module data/list [--alias list] [paths...] [--dry-run]
cinch fix imports [paths...] [--dry-run]
cinch fix codemod [rules.json] [--plugin <mod>:<entry>|all] [--list-plugins] [--dry-run]
```

By default `cinch fix` applies only `SafeAuto` fixes; pass `--suggested` to include semantics-preserving style suggestions, `--dry-run` to preview diffs without writing, and `--strict` to skip any edit that fails re-checking.

## Compilation modes and tradeoffs

Cinch chooses different code-generation and linking paths depending on whether you are optimizing for fast edit-compile-run turnaround or maximum release throughput:

| Mode | Typical use | Backend & linker | Tradeoffs |
| --- | --- | --- | --- |
| **Direct native (fast / dev)** | Fast local builds, rapid iteration, self-hosting dev loop | Flat SoA frontend → LLVM `RAGreedy`-style register allocator → direct AArch64 / x86-64 machine code + in-process Mach-O / ELF64 linker & hardware `CC_SHA256` signing (no Clang/`ld64`/`codesign`) | Millisecond cold builds (~1 ms single file, ~12–14 ms self-compile), but skips LLVM mid-end optimizations (auto-vectorization, LICM, LTO, PGO); links dynamic C libs natively while static `.a` C/C++ archives require release mode or a cached sidecar `.dylib`; currently targets macOS ARM64 and Linux x86-64/ARM64. |
| **In-process JIT (`MAP_JIT` / `cinch jit`)** | `cinch run`, unit tests, REPL, compile-time `meta` evaluation | Direct `MAP_JIT` executable memory (sub-ms, zero disk I/O) or LLVM ORC LLJIT (`cinch jit`) | Fastest turnaround with no output binary on disk; runs in-process (use standalone builds or worker processes for OS fault isolation). |
| **Modular incremental (`local` / `module`)** | Multi-module projects and compiler development | Per-module `.o` compilation cached by `iface_hash` + `.cpk` interfaces + prebuilt `base.o` | Unchanged modules skip recompilation and linking, at the cost of restricting cross-module inlining and unboxing across module boundaries. |
| **Release optimizing (`--opt-level 2\|3`)** | Production binaries, benchmarks, static C/C++ linking, Wasm/cross targets | Full Core simplifier (inlining, contification, CPR, stack alloc, Perceus reuse) → sharded LLVM IR → `clang -O2/-O3` + optional PGO + system `ld64`/`lld` | Peak runtime performance (SIMD/vectorization, LTO, PGO), full static C/C++ archive support, and all 38 target triples including `wasm32`, at the cost of significantly higher compile and link latency. |

Soundness checks (types, ownership/multiplicities, exhaustiveness, effects, coherence, and `#[fip]`/`#[alloc]`) are never silently dropped in fast modes; expensive SMT/`bv_decide` and uncapped `machine` proofs are cached via sealed receipts or recorded explicitly in the build manifest's trust boundary. For full architectural details, see [`design/compilation-modes.md`](../design/compilation-modes.md).

## Querying compile-time tables (`cinch meta`)

Projects using compile-time rules, custom lints, or instrumentation record their derived facts in compiler tables. The `cinch meta` subcommands let you inspect, query, and diff those tables from the command line without editing source files:

| Subcommand | Purpose |
| --- | --- |
| `cinch meta schema [--json]` | List available `meta/*`, `compiler/*`, and user tables with column types and keys. |
| `cinch meta query '<do-expr>' [--format table\|json\|csv]` | Run an ad-hoc read-only query against cached build tables. |
| `cinch meta inspect <scope/Table> [--filter key=val]` | Print converged table or lattice rows in canonical order. |
| `cinch meta explain <Table> <key-or-row>` | Show the derivation tree explaining why a row, cell, or wrapper exists. |
| `cinch meta graph [--strata] [--dot]` | Show table dependencies, evaluation strata, and optional Graphviz output. |
| `cinch meta stats [--explain-plan <rule>]` | Print stratum iteration counts, row counts, join plans, and timing. |
| `cinch meta diff <git-ref>..<git-ref>` | Diff converged tables, diagnostics, wrappers, and artifacts across commits for CI. |

# Flags

## Scoped option namespaces

The Stage 3 CLI groups tuning, verification, lint, and internal compiler flags into four short namespaces (both `-C key=val` and `-Ckey=val` forms are accepted; run `cinch help -C`, `cinch help -V`, `cinch help -W`, or `cinch help -Z` for summaries):

| Namespace | Purpose | Keys / Examples |
| --- | --- | --- |
| `-C <k>[=<v>]` | Codegen, optimization, and linking | `opt-level=0\|1\|2\|3` (shorthand `-O0`..`-O3`, `--release` = `-O2`), `inline=on\|off\|threshold\|benefit`, `reclaim=perceus\|none`, `stack-alloc=on\|off`, `stack-frame-limit=<bytes>`, `target-cpu=native\|generic`, `shared`, `link-obj=<path>`, `runtime-archive=<path>`, `allow-raw-link=<name>` |
| `-V <k>[=<v>]` | Verification profile and proof checking | `profile=dev\|strict\|jpl`, `prims=default\|strict\|lax\|off`, `deny-todo`, `uncapped-models`, `proof-cache=<dir>`, `replay-only` |
| `-W` / `-D` / `-A <r>` | Lint severity overrides | `-W <pack\|code>` (warn), `-D <pack\|code>` (deny as error), `-A <pack\|code>` (allow/suppress) |
| `-Z <k>[=<v>]` | Internal compiler & bootstrap flags | `rc-debug`, `lss-stats`, `dump-core=<stage>`, `escape-report`, `print-link-plan`, `worker=ir\|stream\|object` |

Other global options: `-j` / `--jobs <N>` (worker thread budget), `-w` / `--watch` (re-run on file changes for `check`, `build`, `run`, `test`), `--backend llvm|fast|jit`, `-h` / `--help`, and `-V` / `--version` (when passed standalone without a subcommand).

## Output, linking, and optimization

| Flag | Modes | Effect |
| --- | --- | --- |
| `-o <path>` | `emit ir`, `emit object`, `build` | Output path. `emit object` refuses paths colliding with its `.ll` or `.abi.json` companions. |
| `-O<0\|1\|2\|3>` / `-C opt-level=<n>` | `build`, `run`, `emit object` | Optimization level (legacy alias: `--opt-level <n>`). `--release` is equivalent to `-O2`. |
| `--shared` / `-C shared` | `build` | Emit a self-contained native shared library (no `main` required; atomic output replacement). |
| `--backend <llvm\|fast\|jit>` | `build`, `run`, `test` | Select the LLVM optimizing backend, the fast direct-native backend (`--fast`), or the seed JIT runner. |
| `--native-object <path>` | `build`, `run` | Link an additional native object or static archive (repeatable). |
| `--package-object <path>` | `build`, `run` | Link a separately compiled package object after verifying its SHA-256 against `.abi.json`. |
| `--object-roots <path>` | `emit object` | JSON manifest specifying concrete library variants to retain. |
| `--preserve-wrap-hooks` | `emit object`, `build` | Suppress cross-module inlining of exported functions so `world` `WrapFn` hooks can intercept calls. |
| `--print-link-plan` / `-Z print-link-plan` | `check`, `emit`, `build`, `run` | Print every native link contribution and its requesting package before linking. |
| `--allow-raw-link <name>` | same | Consent to one package's raw linker flags (CLI form of `raw_link` in `.cinchpkg`). |
| `--rebuild` | same | Recompute the package-store entry instead of reusing an existing one. |
| `--` | `run` | Stop parsing compiler flags; forward remaining words to the program (`process/args`). |

## Targets and cross-compilation

| Flag | Modes | Effect |
| --- | --- | --- |
| `--target <triple>` | `check`, `emit-ir`, `emit-object`, `build`, `run` | Select one of five primary triples (38 targets total; see [Chapter 19](19-targets-and-components.md)): `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, or `wasm32-unknown-unknown`. |
| `--runtime-archive <path>` | `build`, `run` | Path to a prebuilt `libcinchruntime.a` for a foreign native `--target`. Verified before linking. |
| `--target-version <ver>` | all compile modes | Platform version evaluated by package manifest `os_version` conditions. |

## Core simplifier and lowering controls

These flags control optimization and memory-lowering passes when compiling or running programs (via `build`, `run`, or IR and object emission):

| Flag | Effect |
| --- | --- |
| `--dump-core <stage>` | Write Core IR beside build artifacts (`checked`, `owned`, or `lowered`). |
| `--max-simplifier-iterations <n>` | Cap Core simplifier passes after specialization (default `4`; `0` disables). |
| `--inline-model <benefit\|threshold>` | Choose Flambda 2 benefit-vs-size inlining (default) or GHC weighted-threshold inlining. |
| `--no-inline` | Disable the simplifier's inliner (`#[inline(never)]` always blocks inlining). |
| `--no-direct-dict-calls` | Keep static dictionary projections as indirect `__apply` calls. |
| `--no-saturate-partial` | Keep single-use partial applications as closures instead of saturated calls. |
| `--no-contify` | Keep tail-only local continuations as closures rather than join points. |
| `--no-specialise-arguments` | Disable call-site argument specialization for known closures and function records. |
| `--no-stack-alloc` | Place all allocations on the heap instead of stack-allocating non-escaping blocks. |
| `--stack-frame-limit <bytes>` | Maximum frame bytes reserved per unit for stack allocation (default `16384`). |
| `--escape-report` | Print the per-class escape census after stack allocation (same as `CINCH_ESCAPE_REPORT=1`). |
| `--no-reclaim` | Omit reference-counting operations (leak-everything baseline; same as `CINCH_RECLAIM=0`). |
| `--emit-interface-optimisations` | Include unfoldings in the `.cpk` package (default for `emit-object`). |
| `--interface-optimisations <pkg>` | Inline unfoldings from a separately built package at call sites. |

Unrecognized words are not rejected as unknown flags: before the entry file they become the entry path, and after the entry file they pass through as program arguments. A recognized flag missing its value exits `2`.

# Core output

Core is the typed, annotated intermediate representation between typechecking and LLVM emission. Inspecting Core shows specialization, reference-count insertion, and target lowering without reading raw LLVM IR.

```sh
cinch emit core main.cinch && \
  cinch emit core main.cinch --stage=owned -o main.owned.core && \
  cinch emit core-check build/main.core && \
  cinch emit core-diff build/main.core build/main.owned.core
```

## Pipeline stages

| Stage | Contents | Target-dependent? |
| --- | --- | --- |
| `checked` (`solved`, `elaborated`) | Elaborated program with resolved dictionaries and evidence; no RC ops or target facts. | No (byte-identical across `--target`) |
| `owned` | Reference-count pass (`dup`, `drop`, `release`, binder classes) applied to `checked`. | No |
| `lowered` | Post-specialization and reference counting: the exact input to LLVM codegen, with target header and selected `prim` bodies. | Yes |

Because specialization runs before reference counting in a full build, `owned` shows the standalone RC pass on `checked` rather than a literal prefix of `lowered`.

Pass `--dump-core=<stage>` to any compile or run command to save Core dumps beside build artifacts: `lowered` writes `build/<entry>.core`, earlier stages write `build/<entry>.<stage>.core`, and `check` writes `checked` since it stops before lowering. Each dump's SHA-256 is recorded in `build/<entry>.manifest.json`.

## Format, verification, and diffing

A Core file has a deterministic header (`core 1`, `module` lines, optional `target`, `source sha256:...`, and external `global` declarations) followed by canonically sorted units whose binders are alpha-numbered (`t0`, `t1`, ...) for stable diffs:

```text
core 1
module main
target aarch64-apple-darwin opt-level 0
source sha256:3196f4bd983c5d0d1821cbb8ba28c1df4a9fe4fc64c81aa0cc08e0277590c964
global data/core/Nil

unit main/main : Int
  @stage(lowered)
  body (let t0 @class(owned)
    (ctor data/core/Nil @classes(T) 0 0)
    (drop t0 @class(owned) (int 0)))
end
```

- **`cinch emit core-check <file.core>`** (legacy alias: `cinch core verify`) re-parses a Core dump and validates its structure, scoping, dictionary slots, and ownership operations. It exits `0` when valid or `1` with `unit:path: message` on error.
- **`cinch emit core-diff <a.core> <b.core>`** (legacy alias: `cinch core diff`) compares two dumps unit by unit in canonical order, ignoring header target lines, and prints the first structural path where they diverge (exit `0` if equal, `1` if different).

# Model inspection (`cinch verify model`)

For modules declaring explicit-state `machine`s, `cinch verify model` (legacy alias: `cinch model`) inspects explored state graphs, finds shortest counterexample traces, and exports Graphviz DOT diagrams even when a `#[invariant]`, `#[liveness]`, or `#[refines]` property fails:

```sh
cinch verify model inspect protocol.cinch [MachineName] [--json] [--model-fail-on-capped]
cinch verify model trace protocol.cinch MachineName --state 4
cinch verify model trace protocol.cinch MachineName --deadlock
cinch verify model trace protocol.cinch MachineName --where '\s -> s.phase == 2'
cinch verify model dot protocol.cinch MachineName -o graph.dot
```

`cinch verify model inspect` reports state and transition counts, deadlocks, action parameter domains, symmetry/POR reductions, and verdicts for every invariant and refinement, exiting `0` if all pass and `1` if any fail. See [Learn Chapter 24](../learn/24-composing-state-machines.md) and [Chapter 30](30-tla-plus-guide-and-value-domains.md) for worked examples.

These commands run directly in the self-hosted compiler. Pass `--interfaces path/to/base.cpk` explicitly, or run from a bootstrap workspace so the base package is discovered automatically. `-V uncapped-models` / `--model-fail-on-capped` (or `CINCH_MODEL_FAIL_ON_CAPPED=1`) turns bounded exploration into a failure; malformed arguments exit `2`, while source, machine lookup, and output-file errors exit `1`.

# Cross compilation

`check`, `emit ir`, and `emit object` support all five triples on any host. The compiler derives OS, architecture, C library, word size, and byte order solely from `--target`, emits the matching LLVM `target triple` and `target datalayout`, and selects matching `#[when(...)]` conditions on imports and declarations as well as target clauses in `prim` bodies:

```sh
cinch emit ir main.cinch --target aarch64-unknown-linux-gnu | grep -E 'target (triple|datalayout)'
```

- **WebAssembly (`wasm32-unknown-unknown`)**: `build` compiles the freestanding runtime archive (`seed/runtime`) on demand and links with `clang -c` plus `wasm-ld` (override via `CINCH_WASM_LD` if not beside Clang or on your PATH). `run` executes the resulting `.wasm` module under Node and returns its exit code.
- **Foreign native targets**: `build` requires `--runtime-archive <path>/libcinchruntime.a` compiled for that target (`cargo build --manifest-path seed/runtime/Cargo.toml --target <triple>`) and a cross-capable `clang` via `CINCH_CLANG`. `run` refuses foreign native binaries because the host cannot execute them.

# Entry points and exit statuses

A pure executable defines `main: Int`. An effectful executable defines `main: [IO r] Int`, receiving root `IO r` authority directly from the host runtime rather than constructing a capability token in user code. The returned integer becomes the process exit code; use `effect/io` or `ioWrite` when you want to print output.

<!-- cinch:run exit=0 -->
```cinch
fib: Nat -> Nat
fib n = if n == 0 then 0 else if n == 1 then 1 else fib (n - 1) + fib (n - 2)

main: Int
main = if fib 10 == 55 then 0 else 1
```

Command-line arguments passed after `<file.cinch>` in `cinch run` arrive via `process/args` (`effect/process`). Use `--` to pass arguments that look like compiler flags:

<!-- cinch:run exit=0 -->
```cinch
import data/list
import data/nat
import effect/process

count: List String -> Nat
count xs = case xs of
  Nil -> 0
  Cons x rest -> 1 + count rest

main: [IO r] Int
main = case process/args of
  Err e -> 99
  Ok words -> nat/to-int (count words)
```

| Exit code | Meaning |
| --- | --- |
| `0` | Success (or program exited `0` under `run`). |
| `1` | Compile/link error, unreadable input, or program exited `1` under `run`. |
| `2` | CLI usage error (`--help`, unknown command, missing flag value, invalid JSON input, or `jit` unavailable). |
| *N* | Under `run`, the executed program's exit status. Run `check` separately to distinguish compile errors from exit code `1`. |

# Diagnostics

Lexer, layout, and parser errors name the file first (`cinch: main.cinch: 2:1: ...`). Checker and backend errors put `line:col` first with the file at the end:

<!-- cinch:reject contains="non-exhaustive patterns: constructor None is not covered" -->
```cinch
data Opt
  | None
  | Some Int

pick: Opt -> Int
pick o = case o of
  Some n -> n

main: Int
main = pick None
```

```text
cinch: 6:10: non-exhaustive patterns: constructor None is not covered (in main.cinch)
```

See [Chapter 21](21-editors-and-diagnostics.md) for a phase-by-phase guide to diagnostics.

# Build artifacts and the package store

Every compile writes a `build/` directory beside the entry file so downstream modules can typecheck against compiled dependencies without re-parsing source code, and so build tools can inspect outputs:

| Path | Contents |
| --- | --- |
| `build/<entry>.cpk` | Binary module interface (`CINCHPK1` v1) caching exported type signatures, dependency hashes, refinement summaries, and compile-time `meta` rules so dependents skip source re-parsing. Inspect as JSON with `cinch iface dump --json`. |
| `build/<entry>.manifest.json` | Build manifest: modules, target/host profiles, assumptions, laws, safety checks, snapshots, and ABI metadata. |
| `build/artifacts/...` | Non-code build outputs generated by compile-time `meta` rules. |

Each compile also populates a per-user package store (`CINCH_STORE`, defaulting to `~/Library/Caches/cinch/store` on macOS or `$XDG_CACHE_HOME/cinch/store` / `~/.cache/cinch/store` on Linux). Writes stage into a temporary directory and swap atomically. Corrupt or incomplete entries rebuild automatically on the next compile; `--rebuild` forces a rewrite.

For continuous reload-on-save workflows, pass `-w` / `--watch` to `cinch check`, `cinch build`, `cinch run`, or `cinch test` (or use `cinch watch check|build|run|serve|query`; see [Chapter 32](32-file-watching.md)) to run a kernel watcher (`inotify`/`kqueue`) and drive incremental resident checks (`cinch daemon start|status|ping|stop`). `cinch repl` and `cinch lsp` share the same incremental engine (see [Chapter 18](18-artifacts-and-incremental.md)).

# Environment variables

| Variable | Scope | Effect |
| --- | --- | --- |
| `CINCH_CLANG` | `build`, `run`, `emit-object` | Override the `clang` binary (must be Clang 19+). |
| `CINCH_WASM_LD` | `wasm32` `build`, `run` | Override the `wasm-ld` linker path. |
| `CINCH_STORE` | All compile modes | Override the package-store cache directory. |
| `CINCH_STDLIB` | All compile modes | Override the standard library package path. |
| `CINCH_RECLAIM` | Codegen | Set to `0` to omit reference-counting ops (same as `--no-reclaim`). |
| `CINCH_NO_CPR` | Codegen | Set to non-`0` to disable constructed-product-result register returns. |
| `CINCH_ESCAPE_REPORT` | Codegen | Set to `1` to print the stack-allocation escape census. |
| `CINCH_REGISTRY`, `CINCH_REGISTRY_TOKEN` | `cinch pkg` | Default registry URL and auth token. |
| `CINCH_LLVM_CONFIG` | Building with `--features jit` | Path to `llvm-config` for ORC LLJIT headers and libraries. |

Compiled executables read runtime tuning variables (such as `CINCH_HEAP_LIMIT`, `CINCH_ALLOC_STATS`, and `CINCH_LEAK_CHECK`) directly, and `cinch run` forwards them unchanged; see [Chapter 25](25-allocators.md#environment-variables).

# Hotpatching and live migrations (`cinch hotpatch`)

`cinch hotpatch` (alias `cinch upgrade`) inspects, verifies, bundles, watches, and rolls back modules registered with `#[hotpatch]`, `Upgrade` instances, and `meta rule` migrations (see [Chapter 17](17-upgrades-and-temporal-contracts.md)):

- `cinch hotpatch inspect <file.cinch> [--json]`: report `#[hotpatch]` slots, state schemas, migration/rollback evidence, foreign C exports, and ABI layouts.
- `cinch hotpatch verify <old.cinch> <new.cinch> [--json]`: verify slot compatibility, required linear migrations, rollback authorization, and dependent staleness.
- `cinch hotpatch bundle <file.cinch> --out-dir <dir> [--from <old.cinch>] [--from-repr <N>] [--state-repr <N>] [--migrate-symbol <sym>] [--rollback-symbol <sym>] [--strategy drain|coexist|checkpoint]`: compile a content-addressed `.so`/`.dylib` and atomically publish `<dir>/<Module>.hotpatch.json`.
- `cinch hotpatch watch <file.cinch> --out-dir <dir> [--interval-ms <N>]`: watch `<file.cinch>` on save and atomically swap the live manifest without breaking the active epoch on compile error.
- `cinch hotpatch rollback <manifest.hotpatch.json> [--json]`: atomically restore the previous authorized revision from `<Module>.hotpatch.history.json`.

# Current boundaries

- **JIT**: Not compiled into the default binary; build with `cargo build --manifest-path seed/Cargo.toml --features jit`.
- **Cross-target bundles**: <span class="support-tag support-tag--partial">Partial</span> `check`, `emit-ir`, and `emit-object` work for all five triples on any host; native cross `build` needs a target `--runtime-archive` and cross `CINCH_CLANG`, while `wasm32-unknown-unknown` builds its own runtime archive and runs under Node.
- **Live hotpatch watch & native bundles**: Supported on native targets via `cinch hotpatch bundle|watch|rollback` and `effect/evolution`. Cross-target distributable bundles remain <span class="support-tag support-tag--planned">Coming soon</span>.
