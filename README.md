# Cinch

Cinch is a strict functional systems language with dependent and refinement types, row-typed effects, linear ownership, and precise reference counting. It compiles through LLVM and WebAssembly to native binaries without a garbage collector.

This repository contains the language, the Rust bootstrap compiler (`seed/`), the self-hosted Cinch compiler (`compiler/`), the runtime and standard library, first-party packages, tooling, and the source for [cinch.systems](https://cinch.systems).

## Why Cinch

- **Checked rules.** Refinement and dependent types, proof tactics, and built-in TLA+-style model checking catch invalid states before code runs.
- **Memory without a GC.** Usage and ownership checking, regions and borrowing, Perceus reference counting, stack allocation, and arenas keep memory use predictable.
- **Explicit effects.** Row-typed effects and lexical capabilities make I/O and other side effects visible in signatures.
- **Native reach.** LLVM and WebAssembly targets, C/C++ interop, structured concurrency, and data-parallel/GPU backends.
- **Self-hosting.** The compiler in `compiler/` compiles itself through a four-stage bootstrap ladder to a Stage 2/Stage 3 fixed point.

Cinch is under active development. The [support matrix](reference/16-support-and-roadmap.md) records the current implementation boundary.

## Get started

Standalone nightly binaries for Linux (x86-64, ARM64) and Apple Silicon macOS are available on the [downloads page](https://cinch.systems/downloads/).

To build the Rust compiler from source, you need Rust with Cargo and `clang` 19 or newer. The `devenv` shell supplies these plus LLVM, Tree-sitter, and Node 24:

```sh
devenv shell

cargo build --manifest-path seed/Cargo.toml --bin cinch
export PATH="$PWD/seed/target/debug:$PATH"

cinch check examples/compiler/fib.cinch
cinch run examples/compiler/fib.cinch
```

If you already have the toolchain installed, skip `devenv shell`. Next, work through [Chapter 1: Build and run your first program](learn/01-first-program.md).

Common commands:

| Task | Command |
| --- | --- |
| Check a program | `cinch check main.cinch` |
| Run a program | `cinch run main.cinch` |
| Build an executable | `cinch build main.cinch -o main` |
| Emit LLVM IR | `cinch emit-ir main.cinch -o main.ll` |
| Inspect Core IR | `cinch core emit main.cinch` |
| Start the REPL or language server | `cinch repl` / `cinch lsp` |

See [Using the compiler](reference/01-using-the-compiler.md) for the full CLI, targets, and build artifacts.

## Documentation

| Resource | Use it for |
| --- | --- |
| [Documentation hub](documentation.md) | Entry point for all guides and task-based links (published at [cinch.systems/documentation](https://cinch.systems/documentation/)) |
| [Language tutorial](learn/00-tutorial.md) | Guided 25-chapter introduction from your first native binary through proofs, concurrency, and model checking |
| [Compiler user's guide](reference/00-guide.md) | Exact syntax, types, effects, memory model, CLI, FFI, packages, and diagnostics |
| [Standard library reference](library/00-index.md) | Generated API reference for `cinch/stdlib`, also searchable at [cinch.systems/packages/search](https://cinch.systems/packages/search/) |
| [Support matrix](reference/16-support-and-roadmap.md) | What each compiler stage implements today |
| [Specifications](specifications/) | Normative language, grammar, FFI, concurrency, runtime, and Wasm specifications |
| [Design notes](design/README.md) | Architecture, compilation modes, ownership, runtime design, and roadmap |

## Repository layout

| Path | Contents |
| --- | --- |
| [`seed/`](seed/README.md) | Rust bootstrap compiler (Stage 0), `cinchruntime`, standard library sources, and the `cinch` CLI |
| [`compiler/`](compiler/README.md) | Self-hosted Cinch compiler, bootstrap pins, conformance notes, and verification evidence |
| `learn/`, `reference/`, `library/` | Tutorial, compiler user's guide, and generated standard library reference |
| `specifications/`, [`design/`](design/README.md) | Normative specifications and architecture documentation |
| `examples/` | Runnable examples and the [example catalogue](examples/catalogue.md) |
| `packages/` | First-party Cinch packages and package catalogue |
| [`tooling/`](tooling/README.md), `tools/` | Bootstrap and build scripts, Tree-sitter grammars, editor integrations, and verification/benchmark drivers |
| [`website/`](website/README.md) | Astro + Starlight site published at [cinch.systems](https://cinch.systems) |
| `registry/`, `benchmarks/`, `tests/` | Package registry prototype, benchmarks, and cross-cutting tests |

## Building and testing

```sh
# Rust compiler and runtime tests
cargo test --manifest-path seed/Cargo.toml --lib
cargo test --manifest-path seed/runtime/Cargo.toml

# Full four-stage self-hosting bootstrap ladder, including the fixed-point check
tooling/bootstrap.sh check

# Fast incremental build of the self-hosted compiler
tooling/module-build.sh
```

[tooling/README.md](tooling/README.md) covers per-module builds, the shared bootstrap cache, PGO, nightly publishing, and CI tooling. Compiler internals are in [compiler/README.md](compiler/README.md) and [seed/README.md](seed/README.md); website development is in [website/README.md](website/README.md).
