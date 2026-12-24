# 1. Build and run your first program

Write a small program and check it with the standalone compiler. To run it as a native executable, you will also need the matching runtime and library files from a source build.

# Install the compiler

On Apple Silicon macOS or Linux (x86-64 or ARM64), install the latest nightly and add its directory to your path.

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://cinch.systems/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
cinch --version
```

The installer verifies the SHA-256 checksum. You can also use the [manual downloads](https://cinch.systems/downloads/).

# A complete program

Create an empty directory, save this as `main.cinch`, and run every command in that directory:

<!-- cinch:run exit=0 -->
```cinch
double: Int -> Int
double n = n + n

main: Int
main = if double 21 == 42 then 0 else 1
```

# Check with the nightly

```sh
cinch --check main.cinch check
echo "$?"
cinch --emit-ir-only main.cinch main.ll
```

A successful check exits 0. The last command writes LLVM IR. Linking it with Clang alone leaves the Cinch runtime symbols unresolved. If you have only the nightly, you can continue reading and checking examples now.

# Build and run with a local toolchain

Start in a [Cinch source checkout](https://github.com/iand675/cinch) with the [build prerequisites](https://github.com/iand675/cinch/blob/main/compiler/README.md#build-prerequisites) and Python 3 installed. The bootstrap check builds the compiler and matching native dependencies. The Python command locates the runtime beside the library object.

```sh
tooling/bootstrap.sh check
stage="$PWD/build/bootstrap/stage3"
objects="$stage/base-objects.json"
runtime=$(python3 -c 'import json, pathlib, sys
print(pathlib.Path(json.load(open(sys.argv[1]))["object"]).with_name("libcinchruntime.a"))' "$objects")
```

In that same shell, change to your program directory. Keep the bootstrap files together so the paths in the object configuration still resolve.

```sh
"$stage/cinch" --interfaces "$stage/base.cpk" --objects "$objects" build "$runtime" answer main.cinch
./answer.exe
echo "$?"
"$stage/cinch" --interfaces "$stage/base.cpk" --objects "$objects" run "$runtime" answer main.cinch
```

`answer` is the output prefix. The compiler writes `answer.ll` and `answer.exe`. The program prints nothing and exits 0 when the comparison succeeds. The final command builds and runs it in one step. Use `--clang PATH` immediately after `build` or `run` to select a specific Clang executable.

# Short commands for the rest of the tutorial

After setting `stage`, `objects` and `runtime` above, paste these shell functions into the same terminal. They use the local toolchain for examples that import library modules. If you open a new terminal, set the three variables and define the functions again.

```sh
cinch_check() {
  "$stage/cinch" --check-types --interfaces "$stage/base.cpk" "$1" check
}
cinch_build() {
  "$stage/cinch" --interfaces "$stage/base.cpk" --objects "$objects" build "$runtime" "$1" "$2"
}
cinch_run() (
  source_file=$1
  shift
  "$stage/cinch" --interfaces "$stage/base.cpk" --objects "$objects" run "$runtime" answer "$source_file" -- "$@"
)
```

Use `cinch_check main.cinch` to check types. On failure, read `check.diagnostics`. Use `cinch_build example main.cinch` to write `example.exe`, or `cinch_run main.cinch` to build and run in one step. Extra arguments after the filename go to the program. Each run replaces the files with the `answer` prefix in the current directory.

# Read the program in source order

A Cinch file gets its module name from its file path (`main.cinch` defines module `main`), so top-level declarations start at column 1 with no `module` header.

`double: Int -> Int` is a type signature. The tight colon `:` attaches to the name being typed (`double:`) and states that `double` takes one `Int` and returns an `Int`. The next line, `double n = n + n`, binds the parameter `n` and evaluates `n + n`.

`main: Int` declares the entry point. Its body applies `double` to `21` (function application uses a space, not parentheses) and compares the result with `==`. An `if` expression requires a `Bool` condition and two matching branches, returning `0` here because `double 21` equals `42`.

# Entry points

Two signatures are accepted for `main`:

| Declaration | Meaning |
| --- | --- |
| `main: Int` | Pure entry point. Its integer value becomes the process exit status. |
| `main: [IO r] Int` | Effectful entry point with host I/O authority, returning the exit status. |

We use `main: Int` until effects appear in chapter 10, then switch to `main: [IO r] Int`. A file defines one root module (and may nest sub-modules inside it), and only the entry module defines `main`.

# Exit statuses

The exit status is one byte. The compiler converts the returned `Int` to a machine integer and the operating system keeps the low eight bits, so values outside 0 to 255 wrap:

| `main` returns | Status |
| --- | --- |
| `0` | 0 |
| `3` | 3 |
| `255` | 255 |
| `256` | 0 |
| `300` | 44 |
| `-1` | 255 |

Return `0` for success and small positive integers for distinct failure cases. Values above 255 wrap silently, so `300` and `44` look identical to a caller.

# What the compiler enforces

- Top-level declarations start at column 1; the file path supplies the module name.
- Every top-level value requires a type signature with `:`.
- `main` has type `Int` or `[IO r] Int`, and only the entry module defines it.
- Every expression has one static type. Passing too many arguments to a function is a compile error.
- Branches of `if` must agree on their type, and the condition must have type `Bool`.

# Diagnostics you will meet

Messages follow the shape `cinch: LINE:COL: message (in FILE)`:

| Message | What produced it |
| --- | --- |
| `cinch: 2:8: type mismatch: expected Bool, got Int (in main.cinch)` | `main: Int` with the body `True` |
| `cinch: 5:15: type mismatch: expected Bool, got Int (in main.cinch)` | `double True` where `double: Int -> Int` |
| `cinch: main must have type Int or [IO r] Int, got Nat` | `main: Nat` |
| ``cinch: this program has no `main`; `emit-ir`, `build`, and `run` need `main: Int` in the entry module`` | `build` or `run` on a file with no `main` |

# A type error and a failed check

A type error stops compilation before any binary exists, whereas a failed runtime check compiles and exits nonzero.

Here the type checker rejects `main = True` because `True` is a `Bool` where `main` promises an `Int`:

<!-- cinch:reject contains="type mismatch: expected Bool, got Int" -->
```cinch
main: Int
main = True
```

By contrast, this program is well typed, builds, and exits 1 because `double 20` is `40`, not `42`:

<!-- cinch:run exit=1 -->
```cinch
double: Int -> Int
double n = n + n

main: Int
main = if double 20 == 42 then 0 else 1
```

The type checker verifies types, not business logic: a program that passes `check` can still take the `else` branch and exit 1.

# Format, lint, and fix as you go

The `cinch` CLI also formats code, checks for common pitfalls, and applies safe automated fixes:

```sh
cinch fmt main.cinch          # format into Cinch's standard layout (use --check in CI)
cinch lint main.cinch         # check for common bugs, performance traps, and simpler idioms
cinch fix main.cinch          # apply compiler-verified fixes (add --dry-run to preview)
```

Pass `--lint` to run typechecking and linting together (`cinch check --lint main.cinch`), or `-w` to re-check automatically whenever you save (`cinch check -w main.cinch`). See [Using the compiler](../reference/01-using-the-compiler.md) for the full command reference.

# Exercises

1. Add `triple: Int -> Int` with its definition, and make `main` succeed only when `triple 14 == 42`.

<details><summary>Answer</summary>

Write `triple: Int -> Int` above `triple n = n + n + n` (or `triple n = n * 3`) at column 1, and set `main = if triple 14 == 42 then 0 else 1`.

</details>

2. Make the program exit with status `3` when `double 5 == 10`, and `0` otherwise. Then change `3` to `259` and explain the status you observe.

<details><summary>Answer</summary>

`main = if double 5 == 10 then 3 else 0` exits 3. Changing `3` to `259` still exits 3, because the operating system keeps only the low eight bits of the result (`259 - 256 = 3`).

</details>

Next: [values, expressions, and layout](02-values-and-layout.md).
