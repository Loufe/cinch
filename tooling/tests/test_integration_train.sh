#!/usr/bin/env bash
# Offline regression test for tooling/integration-train.sh Darwin path gating
# and runner-cancellation label preservation.
set -euo pipefail

SCRIPT_SRC="$(cd "$(dirname "$0")/.." && pwd)/integration-train.sh"
SETUP_DRIVERS_SRC="$(cd "$(dirname "$0")/.." && pwd)/setup-git-drivers.sh"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Mock `gh` CLI recording every invocation so we can assert label transitions.
mkdir -p "$TMP/bin"
GH_LOG="$TMP/gh.log"
cat > "$TMP/bin/gh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$GH_LOG_FILE"
exit 0
EOF
chmod +x "$TMP/bin/gh"
export PATH="$TMP/bin:$PATH"
export GH_LOG_FILE="$GH_LOG"

# Minimal git repository simulating origin/main + two feature branches.
REPO="$TMP/repo"
mkdir -p "$REPO/tooling" "$REPO/compiler/cinch" "$REPO/seed/runtime"
cp "$SCRIPT_SRC" "$REPO/tooling/integration-train.sh"
cp "$SETUP_DRIVERS_SRC" "$REPO/tooling/setup-git-drivers.sh"
chmod +x "$REPO/tooling/integration-train.sh" "$REPO/tooling/setup-git-drivers.sh"

cd "$REPO"
git init -q -b main
git config user.name "Test"
git config user.email "test@example.com"
echo "base" > compiler/cinch/foo.cinch
git add .
git commit -q -m "base"
git update-ref refs/remotes/origin/main HEAD

# Branch 1: pure Cinch compiler edit -> needs_darwin must be false.
git checkout -q -b lane/pure-cinch main
echo "pure edit" >> compiler/cinch/foo.cinch
git commit -q -am "pure cinch edit"
git update-ref refs/remotes/origin/lane/pure-cinch HEAD

git checkout -q main
# Also expose local refs/heads/lane/pure-cinch via `origin` remote pointing to self.
git remote add origin "$REPO"

OUT1="$TMP/gh_out1"
MAN1="$TMP/manifest1.json"
bash tooling/integration-train.sh assemble \
  --train-branch train/test-1 \
  --manifest "$MAN1" \
  --lanes lane/pure-cinch \
  --base origin/main \
  --github-output "$OUT1" \
  --no-push --no-comment

grep -Fxq "needs_darwin=false" "$OUT1"
test "$(jq -r '.needs_darwin' "$MAN1")" = "false"

# Branch 2: touches seed/runtime/ -> needs_darwin must be true.
git checkout -q -b lane/runtime-edit main
echo "int x;" > seed/runtime/rt.c
git add seed/runtime/rt.c
git commit -q -m "runtime edit"

OUT2="$TMP/gh_out2"
MAN2="$TMP/manifest2.json"
bash tooling/integration-train.sh assemble \
  --train-branch train/test-2 \
  --manifest "$MAN2" \
  --lanes lane/runtime-edit \
  --base origin/main \
  --github-output "$OUT2" \
  --no-push --no-comment

grep -Fxq "needs_darwin=true" "$OUT2"
test "$(jq -r '.needs_darwin' "$MAN2")" = "true"

# Simulate a PR in manifest to verify `--outcome cancelled` NEVER adds `train:failed`,
# whereas `--outcome failure` DOES add `train:failed`.
jq '.boarded[0].pr = 999' "$MAN2" > "$TMP/manifest_pr.json"

: > "$GH_LOG"
if bash tooling/integration-train.sh land \
  --manifest "$TMP/manifest_pr.json" \
  --outcome cancelled \
  --mode land \
  --run-url "https://example.invalid/runs/1" \
  --no-push; then
  echo "expected non-zero exit on cancelled outcome" >&2
  exit 1
fi
if grep -q "train:failed" "$GH_LOG"; then
  echo "ERROR: cancelled outcome poisoned PR with train:failed!" >&2
  cat "$GH_LOG" >&2
  exit 1
fi
grep -q "pr comment 999" "$GH_LOG"

: > "$GH_LOG"
if bash tooling/integration-train.sh land \
  --manifest "$TMP/manifest_pr.json" \
  --outcome failure \
  --mode land \
  --run-url "https://example.invalid/runs/2" \
  --no-push; then
  echo "expected non-zero exit on failure outcome" >&2
  exit 1
fi
grep -q -- "--add-label train:failed" "$GH_LOG"

echo "test_integration_train.sh: ALL PASSED"
