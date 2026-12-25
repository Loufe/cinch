#!/usr/bin/env bash
# Offline regression test for tooling/integration-train.sh Darwin path gating
# and runner-cancellation label preservation.
set -euo pipefail

SCRIPT_SRC="$(cd "$(dirname "$0")/.." && pwd)/integration-train.sh"
SETUP_DRIVERS_SRC="$(cd "$(dirname "$0")/.." && pwd)/setup-git-drivers.sh"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Mock `gh` CLI recording every invocation and serving canned JSON responses
# when `GH_MOCK_PR_LIST` or `GH_MOCK_PR_VIEW_<NUM>` are set.
mkdir -p "$TMP/bin"
GH_LOG="$TMP/gh.log"
cat > "$TMP/bin/gh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$GH_LOG_FILE"
if [[ "${1:-}" == "pr" && "${2:-}" == "list" && -n "${GH_MOCK_PR_LIST:-}" && -f "${GH_MOCK_PR_LIST}" ]]; then
  cat "$GH_MOCK_PR_LIST"
  exit 0
fi
if [[ "${1:-}" == "pr" && "${2:-}" == "view" && -n "${3:-}" ]]; then
  var_name="GH_MOCK_PR_VIEW_${3}"
  mock_file="${!var_name:-}"
  if [[ -n "$mock_file" && -f "$mock_file" ]]; then
    cat "$mock_file"
    exit 0
  fi
fi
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

# --- Test 3: Pre-boarding CI check gate & green-first wave tiering ---
# Create 3 synthetic PR refs on origin (`refs/pull/101/head`, `102`, `103`):
#   PR 101: red `Compiler (x86_64-linux)` -> must be evicted as `train:failed` before assembly
#   PR 102: green `Compiler (x86_64-linux)` -> must be boarded in this wave
#   PR 103: `IN_PROGRESS` CI -> must be deferred (retaining `train:ready`) while 102 lands first
git checkout -q -b lane/pr-101 main
echo "101" > compiler/cinch/p101.cinch
git add compiler/cinch/p101.cinch && git commit -q -m "pr 101"
git update-ref refs/pull/101/head HEAD

git checkout -q -b lane/pr-102 main
echo "102" > compiler/cinch/p102.cinch
git add compiler/cinch/p102.cinch && git commit -q -m "pr 102"
git update-ref refs/pull/102/head HEAD

git checkout -q -b lane/pr-103 main
echo "103" > compiler/cinch/p103.cinch
git add compiler/cinch/p103.cinch && git commit -q -m "pr 103"
git update-ref refs/pull/103/head HEAD
git checkout -q main

cat > "$TMP/pr_list.json" <<'EOF'
[
  {
    "number": 101,
    "title": "Broken Stage 0 syntax",
    "headRefName": "fix/broken",
    "baseRefName": "main",
    "isDraft": false,
    "state": "OPEN",
    "labels": [{"name": "train:ready"}],
    "statusCheckRollup": [
      {"__typename": "CheckRun", "name": "Compiler (x86_64-linux)", "status": "COMPLETED", "conclusion": "FAILURE"}
    ]
  },
  {
    "number": 102,
    "title": "Verified green PR",
    "headRefName": "fix/green",
    "baseRefName": "main",
    "isDraft": false,
    "state": "OPEN",
    "labels": [{"name": "train:ready"}],
    "statusCheckRollup": [
      {"__typename": "CheckRun", "name": "Compiler (x86_64-linux)", "status": "COMPLETED", "conclusion": "SUCCESS"},
      {"__typename": "CheckRun", "name": "Compiler (aarch64-darwin)", "status": "COMPLETED", "conclusion": "CANCELLED"}
    ]
  },
  {
    "number": 103,
    "title": "Still running CI PR",
    "headRefName": "fix/pending",
    "baseRefName": "main",
    "isDraft": false,
    "state": "OPEN",
    "labels": [{"name": "train:ready"}],
    "statusCheckRollup": [
      {"__typename": "CheckRun", "name": "Compiler (x86_64-linux)", "status": "IN_PROGRESS", "conclusion": ""}
    ]
  }
]
EOF

: > "$GH_LOG"
MAN3="$TMP/manifest3.json"
GH_MOCK_PR_LIST="$TMP/pr_list.json" bash tooling/integration-train.sh assemble \
  --train-branch train/test-3 \
  --manifest "$MAN3" \
  --base origin/main \
  --no-push

# Only PR 102 should be boarded; PR 101 must be marked train:failed; PR 103 untouched.
test "$(jq -r '[.boarded[].pr] | join(",")' "$MAN3")" = "102"
grep -q "pr edit 101 --add-label train:failed" "$GH_LOG"
if grep -q "pr edit 103" "$GH_LOG"; then
  echo "ERROR: deferred pending-CI PR 103 had its labels modified!" >&2
  cat "$GH_LOG" >&2
  exit 1
fi

# --- Test 4: Multi-PR wave failure auto-bisects instead of blanket-poisoning ---
jq '.boarded = [
  {"kind":"pr","pr":102,"ref":"fix/green","title":"Green A"},
  {"kind":"pr","pr":103,"ref":"fix/pending","title":"Green B"}
]' "$MAN3" > "$TMP/manifest_multi.json"

cat > "$TMP/view_ok.json" <<'EOF'
{"statusCheckRollup":[{"__typename":"CheckRun","name":"Compiler (x86_64-linux)","status":"COMPLETED","conclusion":"SUCCESS"}]}
EOF

: > "$GH_LOG"
if GH_MOCK_PR_VIEW_102="$TMP/view_ok.json" GH_MOCK_PR_VIEW_103="$TMP/view_ok.json" \
  bash tooling/integration-train.sh land \
    --manifest "$TMP/manifest_multi.json" \
    --outcome failure \
    --mode land \
    --run-url "https://example.invalid/runs/4" \
    --no-push; then
  echo "expected non-zero exit on multi-PR failure" >&2
  exit 1
fi
if grep -q "train:failed" "$GH_LOG"; then
  echo "ERROR: multi-PR failure blanket-labeled healthy PRs with train:failed!" >&2
  cat "$GH_LOG" >&2
  exit 1
fi
grep -q "pr comment 102" "$GH_LOG"
grep -q "pr comment 103" "$GH_LOG"

# --- Test 5: Multi-PR wave failure evicts ONLY the newly-red PR when an individual check failed ---
cat > "$TMP/view_bad.json" <<'EOF'
{"statusCheckRollup":[{"__typename":"CheckRun","name":"Compiler (x86_64-linux)","status":"COMPLETED","conclusion":"FAILURE"}]}
EOF

: > "$GH_LOG"
if GH_MOCK_PR_VIEW_102="$TMP/view_ok.json" GH_MOCK_PR_VIEW_103="$TMP/view_bad.json" \
  bash tooling/integration-train.sh land \
    --manifest "$TMP/manifest_multi.json" \
    --outcome failure \
    --mode land \
    --run-url "https://example.invalid/runs/5" \
    --no-push; then
  echo "expected non-zero exit on culprit eviction" >&2
  exit 1
fi
grep -q "pr edit 103 --add-label train:failed" "$GH_LOG"
if grep -q "pr edit 102 --add-label train:failed" "$GH_LOG"; then
  echo "ERROR: healthy PR 102 was wrongly marked train:failed alongside culprit 103!" >&2
  cat "$GH_LOG" >&2
  exit 1
fi

echo "test_integration_train.sh: ALL PASSED"
