#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
export CINCH_TEST_ROOT="$root"
export CODEMOD_FIXTURES="${CODEMOD_FIXTURES:-codemod}"
bin=$(mktemp "${TMPDIR:-/tmp}/cinch-stage3-codemod.XXXXXX")
trap 'rm -f "$bin"' EXIT HUP INT TERM
rustc --edition=2021 --test "$root/tooling/tests/test_stage3_codemod.rs" -o "$bin"
"$bin" --test-threads=1 "$@"
