#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
export CINCH_TEST_ROOT="$root"
export CODEMOD_FIXTURES="library"
export CINCH_TEST_COMPILER="${CINCH_TEST_COMPILER:-$root/build/modules/cinch}"
if [ ! -x "$CINCH_TEST_COMPILER" ]; then
  echo "run_stage3_library: missing Stage 3 compiler $CINCH_TEST_COMPILER; run tooling/module-build.sh --fixpoint" >&2
  exit 1
fi
exec "$root/tooling/tests/run_stage3_codemod.sh" "$@"
