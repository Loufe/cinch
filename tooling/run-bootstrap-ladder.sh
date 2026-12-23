#!/usr/bin/env bash
# Use the bootstrap source snapshot so generated host, ABI and epoch
# modules match the compiler. Each rung gets its own Main.cinch.
#
# Usage:
#   tooling/run-bootstrap-ladder.sh                          # type-check the ladder's modules
#   tooling/run-bootstrap-ladder.sh --all-programs           # build and run every rung program
#   tooling/run-bootstrap-ladder.sh programs/Run.Parse.cinch # run one rung program
#
# `--all-programs` asks whether each rung's artifact is RUNNABLE, which the
# design document requires of every milestone: it assembles a project per
# program and reports the program's own exit code, judging only whether the
# program BUILT (the compiler prints `cinch: ...` on stderr when it does not).
# A rung's exit code is its own business: `Cinch.Test`'s failing-suite
# program exits nonzero on purpose. Whether a rung is correct is its test's
# claim, not this script's.
#
# Requirements: a Rust toolchain (the script drives `cargo run` from
# seed/), and clang on PATH for the rungs that link.
set -euo pipefail

# This script runs from the root, outside Cargo's seed-local config.
export CARGO_BUILD_JOBS=1
export RUST_TEST_THREADS=1
export CARGO_PROFILE_DEV_CODEGEN_UNITS=1
export CARGO_PROFILE_TEST_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1

# Cargo's seed/.cargo/config.toml is not read when this script is
# launched from the repository root. Apply the ladder's heap guard here.
heap_limit="${CINCH_HEAP_LIMIT:-2G}"
if [[ ! "$heap_limit" =~ ^([0-9]+)([KkMmGg]?)$ ]]; then
  echo "run-bootstrap-ladder: CINCH_HEAP_LIMIT must be a positive size, at most 2G" >&2
  exit 2
fi
heap_number="${BASH_REMATCH[1]}"
heap_suffix="${BASH_REMATCH[2]}"
while [[ ${#heap_number} -gt 1 && "$heap_number" == 0* ]]; do heap_number="${heap_number#0}"; done
case "$heap_suffix" in
  G|g) heap_max=2 ;;
  M|m) heap_max=2048 ;;
  K|k) heap_max=2097152 ;;
  *) heap_max=2147483648 ;;
esac
if [[ "$heap_number" == 0 || ${#heap_number} -gt ${#heap_max} || ( ${#heap_number} -eq ${#heap_max} && "$heap_number" > "$heap_max" ) ]]; then
  echo "run-bootstrap-ladder: CINCH_HEAP_LIMIT must be positive and at most 2G" >&2
  exit 2
fi
export CINCH_HEAP_LIMIT="$heap_limit"

root="$(cd "$(dirname "$0")/.." && pwd)"
seed="$root/seed"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
dir="$scratch/sources"
"$root/tooling/bootstrap.sh" collect-sources --output-dir "$dir"

if [ "$#" -eq 0 ]; then
  # No program given: type-check every ladder module as a project. A module
  # that is not the entry still has to resolve and type-check, and doing it
  # from the CLI is evidence that the artifacts do not depend on the test
  # harness for their correctness.
  failed=0
  while IFS= read -r -d '' f; do
    name="${f#"$dir"/}"
    if cargo run -q --manifest-path "$seed/Cargo.toml" --bin cinch -- check "$dir/$name" >/dev/null 2>&1; then
      echo "run-bootstrap-ladder: OK   $name"
    else
      echo "run-bootstrap-ladder: FAIL $name"
      failed=$((failed + 1))
    fi
  done < <(find "$dir/cinch" -name '*.cinch' -print0)
  if [ "$failed" -ne 0 ]; then
    echo "run-bootstrap-ladder: $failed module(s) did not check"
    exit 1
  fi
  echo "run-bootstrap-ladder: every ladder module checks"
  exit 0
fi

if [ "$1" = "--all-programs" ]; then
  # One project per program: every program declares `module Main`, so they
  # cannot share a directory.
  built=0
  broke=0
  for prog in "$root"/compiler/programs/Run.*.cinch; do
    [ -f "$prog" ] || continue
    name="$(basename "$prog")"
    one="$scratch/project"
    cp -R "$dir/." "$one/"
    cp "$prog" "$one/Main.cinch"
    "$root/tooling/bootstrap.sh" stdlib-closure "$one"
    err="$scratch/build.log"
    if ! cargo run -q --manifest-path "$seed/Cargo.toml" --bin cinch -- build "$one/Main.cinch" -o "$one/program" 2>"$err"; then
      echo "run-bootstrap-ladder: DID NOT BUILD $name"
      tail -20 "$err"
      broke=$((broke + 1))
    else
      set +e
      (cd "$one" && "$one/program")
      code=$?
      set -e
      echo "run-bootstrap-ladder: ran $name, exit $code"
      built=$((built + 1))
    fi
    rm -rf "$one" "$err"
  done
  echo "run-bootstrap-ladder: $built program(s) built and ran, $broke did not build"
  [ "$broke" -eq 0 ] || exit 1
  exit 0
fi

program="$1"
shift
[ -f "$program" ] || program="$root/compiler/$program"
if [ ! -f "$program" ]; then
  echo "run-bootstrap-ladder: no such program: $program" >&2
  exit 2
fi
cp "$program" "$dir/Main.cinch"
"$root/tooling/bootstrap.sh" stdlib-closure "$dir"
cargo run -q --manifest-path "$seed/Cargo.toml" --bin cinch -- run "$dir/Main.cinch" -- "$@"
