#!/usr/bin/env bash
# CI release train / integration-wave driver for Cinch.
#
# Batches ready lane PRs (or explicit branch/PR targets) onto a temporary
# integration branch using the conflict-free 3-way set-merge driver for
# `compiler/pins/*-roots.json`, enforces main-only lockfile policy, isolates
# conflicting candidates without blocking the wave, and fast-forwards `main`
# only after a single full cold 4-stage verification wave passes.
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

MAIN_ONLY_FILES=(
  "compiler/pins/stage0.lock.json"
  "compiler/pins/library-provider.lock.json"
  "compiler/evidence/other/bootstrap-telemetry-baseline.json"
)

CLEANUP_FILES=()
CLEANUP_TRAIN_BRANCH=""
CLEANUP_NO_PUSH=0

on_exit() {
  local f
  # macOS Bash 3.2 treats an empty array as unset under nounset.
  for f in "${CLEANUP_FILES[@]:-}"; do
    [[ -n "$f" ]] && rm -f "$f"
  done
  if (( CLEANUP_NO_PUSH == 0 )) && [[ -n "$CLEANUP_TRAIN_BRANCH" ]]; then
    git push origin --delete "$CLEANUP_TRAIN_BRANCH" >/dev/null 2>&1 || true
  fi
}
trap on_exit EXIT

usage() {
  cat <<'EOF'
Usage:
  tooling/integration-train.sh assemble --train-branch BRANCH --manifest FILE
      [--lanes CSV] [--base origin/main] [--max-batch N] [--github-output FILE]
      [--no-push] [--no-comment]
  tooling/integration-train.sh land --manifest FILE --outcome success|failure|cancelled
      [--mode land|dry-run] [--run-url URL] [--no-push] [--no-comment]
  tooling/integration-train.sh status
  tooling/integration-train.sh board <PR_NUMBER>
  tooling/integration-train.sh dispatch [--lanes CSV] [--mode land|dry-run] [--platforms auto|all|linux]
EOF
}

# Summarize a PR's CI rollup (ignoring Vercel preview noise and cancelled/skipped runs)
# as JSON: {"failed_checks":[...],"verified_green":bool,"pending_ci":bool}.
summarize_pr_checks() {
  local rollup_json="${1:-[]}"
  jq -cn --argjson r "$rollup_json" '
    ($r // [] | map(select(
      (.__typename == "CheckRun" or .__typename == null) and
      ((.name // "") | test("^Vercel") | not)
    ))) as $checks |
    ($checks | map(select(.conclusion == "FAILURE" or .conclusion == "TIMED_OUT" or .conclusion == "ACTION_REQUIRED") | .name)) as $failed |
    ($checks | map(select(.status != "COMPLETED" and .status != null) | .name)) as $pending |
    ($checks | map(select(.conclusion == "SUCCESS") | .name)) as $passed |
    {
      failed_checks: $failed,
      pending_ci: (($pending | length) > 0),
      verified_green: (
        ($failed | length) == 0 and
        ($pending | length) == 0 and
        (
          ($passed | any(test("linux"))) or
          (($checks | length) > 0 and ($checks | map(select((.name // "") | test("^Compiler "))) | length) == 0 and ($passed | length) > 0)
        )
      )
    }
  '
}

dispatch_followup_train() {
  local lanes_csv="$1" no_push="$2" reason="$3"
  if (( no_push != 0 )); then
    echo "train: [no-push] skipping follow-up dispatch (lanes='${lanes_csv}', reason=${reason})"
    return 0
  fi
  echo "train: dispatching follow-up wave (lanes='${lanes_csv}', reason=${reason})"
  gh workflow run integration-train.yml \
    -f "lanes=${lanes_csv}" \
    -f "mode=land" \
    -f "platforms=auto" >/dev/null 2>&1 || echo "train: warning: follow-up workflow dispatch failed" >&2
}

drain_remaining_queue_if_any() {
  local no_push="$1" reason="$2"
  local remaining_count
  remaining_count="$(gh pr list --state open --base main --label "train:ready" --limit 50 --json number 2>/dev/null | jq 'length' 2>/dev/null || echo 0)"
  if [[ "$remaining_count" =~ ^[0-9]+$ ]] && (( remaining_count > 0 )); then
    dispatch_followup_train "" "$no_push" "${reason} (${remaining_count} train:ready PR(s) waiting)"
  fi
}

ensure_label() {
  local name="$1" color="$2" desc="$3"
  gh label create "$name" --color "$color" --description "$desc" --force >/dev/null 2>&1 || true
}

pr_comment() {
  local pr="$1" body="$2" no_comment="$3"
  if [[ "$no_comment" == "1" || -z "$pr" ]]; then
    return 0
  fi
  gh pr comment "$pr" --body "$body" >/dev/null || true
}

pr_swap_labels() {
  local pr="$1" remove_lbl="$2" add_lbl="$3" no_comment="$4"
  if [[ "$no_comment" == "1" || -z "$pr" ]]; then
    return 0
  fi
  if [[ -n "$remove_lbl" ]]; then
    gh pr edit "$pr" --remove-label "$remove_lbl" >/dev/null 2>&1 || true
  fi
  if [[ -n "$add_lbl" ]]; then
    case "$add_lbl" in
      train:ready)    ensure_label "train:ready"    "0e8a16" "Queued for the next CI integration release train" ;;
      train:conflict) ensure_label "train:conflict" "d93f0b" "Skipped by integration release train due to merge conflict or policy check" ;;
      train:failed)   ensure_label "train:failed"   "b60205" "Integration release train verification failed" ;;
    esac
    gh pr edit "$pr" --add-label "$add_lbl" >/dev/null 2>&1 || true
  fi
}

touches_main_only_files() {
  local base_sha="$1" head_sha="$2"
  local changed f
  changed="$(git diff --name-only "$base_sha...$head_sha")"
  for f in "${MAIN_ONLY_FILES[@]}"; do
    if printf '%s\n' "$changed" | grep -Fxq "$f"; then
      printf '%s\n' "$f"
      return 0
    fi
  done
  return 1
}

wave_needs_darwin() {
  local base_sha="$1" head_sha="$2"
  local changed path
  changed="$(git diff --name-only "$base_sha...$head_sha")"
  while IFS= read -r path; do
    [[ -z "$path" ]] && continue
    case "$path" in
      seed/runtime/*|packages/stdlib/prim/sys/*|packages/stdlib/foreign/*|tools/*|tooling/nix/*|flake.nix|flake.lock|ci/*|.github/workflows/*|*darwin*|*macos*)
        return 0
        ;;
    esac
  done <<<"$changed"
  return 1
}

cmd_assemble() {
  local train_branch="" manifest="" lanes="" base_ref="origin/main" gh_out=""
  local max_batch="${TRAIN_MAX_BATCH:-5}"
  local no_push=0 no_comment=0

  while [[ $# -gt 0 ]]; do
    case "$1" in
      --train-branch)  train_branch="$2"; shift 2 ;;
      --manifest)      manifest="$2"; shift 2 ;;
      --lanes)         lanes="$2"; shift 2 ;;
      --base)          base_ref="$2"; shift 2 ;;
      --max-batch)     max_batch="$2"; shift 2 ;;
      --github-output) gh_out="$2"; shift 2 ;;
      --no-push)       no_push=1; shift ;;
      --no-comment)    no_comment=1; shift ;;
      -h|--help)       usage; exit 0 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done

  if [[ -z "$train_branch" || -z "$manifest" ]]; then
    echo "assemble requires --train-branch and --manifest" >&2
    exit 2
  fi

  # Install the 3-way set-merge driver so compiler/pins/*-roots.json merges cleanly.
  "$ROOT/tooling/setup-git-drivers.sh" >/dev/null

  git config user.name  "${GIT_AUTHOR_NAME:-cinch-release-train[bot]}"
  git config user.email "${GIT_AUTHOR_EMAIL:-cinch-release-train[bot]@users.noreply.github.com}"

  local base_sha
  base_sha="$(git rev-parse "$base_ref")"

  # Build candidate list as JSON lines: {"kind":"pr"|"branch","pr":num|null,"ref":"...","title":"...","allow_pin_bump":bool,"rollup":[...]}
  local raw_candidates_file candidates_file
  raw_candidates_file="$(mktemp)"
  candidates_file="$(mktemp)"
  CLEANUP_FILES+=("$raw_candidates_file" "$candidates_file")

  local skipped_json="[]"

  if [[ -n "$lanes" ]]; then
    local IFS=','
    for raw in $lanes; do
      local item
      item="$(printf '%s' "$raw" | xargs)"
      [[ -z "$item" ]] && continue
      if [[ "$item" =~ ^#?([0-9]+)$ ]]; then
        local pr_num="${BASH_REMATCH[1]}"
        gh pr view "$pr_num" --json number,title,headRefName,baseRefName,isDraft,state,labels \
          | jq -c '{
              kind: "pr",
              pr: .number,
              ref: .headRefName,
              base: .baseRefName,
              draft: .isDraft,
              state: .state,
              title: .title,
              allow_pin_bump: ((.labels // []) | map(.name) | index("train:allow-pin-bump") != null)
            }' >> "$candidates_file"
      else
        jq -cn --arg ref "$item" '{
          kind: "branch",
          pr: null,
          ref: $ref,
          base: "main",
          draft: false,
          state: "OPEN",
          title: $ref,
          allow_pin_bump: false
        }' >> "$candidates_file"
      fi
    done
  else
    gh pr list --state open --base main --label "train:ready" --limit 50 \
      --json number,title,headRefName,baseRefName,isDraft,state,labels,statusCheckRollup \
      | jq -c 'sort_by(.number)[] | {
          kind: "pr",
          pr: .number,
          ref: .headRefName,
          base: .baseRefName,
          draft: .isDraft,
          state: .state,
          title: .title,
          allow_pin_bump: ((.labels // []) | map(.name) | index("train:allow-pin-bump") != null),
          rollup: (.statusCheckRollup // [])
        }' >> "$raw_candidates_file"

    # Pre-boarding CI check gate & green-first wave tiering:
    # 1. Evict PRs with a failing CheckRun (`train:ready` -> `train:failed`) before assembly.
    # 2. If any eligible PRs are already verified-green on CI, board only verified-green PRs
    #    in this wave (keeping `train:ready` on still-running/queued PRs for the next wave).
    local green_file pending_file
    green_file="$(mktemp)"
    pending_file="$(mktemp)"
    CLEANUP_FILES+=("$green_file" "$pending_file")

    while IFS= read -r raw_cand; do
      [[ -z "$raw_cand" ]] && continue
      local pr ref rollup_str check_summary failed_csv verified_green clean_cand
      pr="$(jq -r '.pr // ""' <<<"$raw_cand")"
      ref="$(jq -r '.ref' <<<"$raw_cand")"
      rollup_str="$(jq -c '.rollup // []' <<<"$raw_cand")"
      clean_cand="$(jq -c 'del(.rollup)' <<<"$raw_cand")"
      check_summary="$(summarize_pr_checks "$rollup_str")"
      failed_csv="$(jq -r '.failed_checks | join(", ")' <<<"$check_summary")"
      verified_green="$(jq -r '.verified_green' <<<"$check_summary")"

      if [[ -n "$failed_csv" ]]; then
        echo "train: evicting ${ref} (PR #${pr}) before assembly due to failing CI check(s): ${failed_csv}"
        skipped_json="$(jq -c --argjson c "$clean_cand" --arg r "ci-check-failed:${failed_csv}" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
        pr_swap_labels "$pr" "train:ready" "train:failed" "$no_comment"
        pr_comment "$pr" "Integration train evicted PR #${pr} before wave assembly because its individual CI check(s) failed: \`${failed_csv}\`. Fix the failing check, push, and re-board with \`tooling/integration-train.sh board ${pr}\`." "$no_comment"
        continue
      fi

      if [[ "$verified_green" == "true" ]]; then
        printf '%s\n' "$clean_cand" >> "$green_file"
      else
        printf '%s\n' "$clean_cand" >> "$pending_file"
      fi
    done < "$raw_candidates_file"

    if [[ -s "$green_file" ]]; then
      cp "$green_file" "$candidates_file"
      if [[ -s "$pending_file" ]]; then
        local deferred_prs
        deferred_prs="$(jq -r '"#\(.pr)"' "$pending_file" | paste -sd ',' -)"
        echo "train: prioritizing verified-green PRs first; deferring pending-CI PR(s) (${deferred_prs}) to next wave"
      fi
    else
      cp "$pending_file" "$candidates_file"
    fi
  fi

  local boarded_json="[]"
  local boarded_so_far=0
  git checkout -B "$train_branch" "$base_sha" >/dev/null 2>&1

  while IFS= read -r cand; do
    [[ -z "$cand" ]] && continue
    if [[ -z "$lanes" ]] && (( max_batch > 0 && boarded_so_far >= max_batch )); then
      local deferred_pr
      deferred_pr="$(jq -r '.pr // .ref' <<<"$cand")"
      echo "train: reached max-batch (${max_batch}); leaving #${deferred_pr} queued with train:ready for follow-up wave"
      skipped_json="$(jq -c --argjson c "$cand" --arg r "deferred-batch-cap:${max_batch}" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
      continue
    fi
    local kind pr ref base draft state title allow_pin
    kind="$(jq -r '.kind' <<<"$cand")"
    pr="$(jq -r '.pr // ""' <<<"$cand")"
    ref="$(jq -r '.ref' <<<"$cand")"
    base="$(jq -r '.base' <<<"$cand")"
    draft="$(jq -r '.draft' <<<"$cand")"
    state="$(jq -r '.state' <<<"$cand")"
    title="$(jq -r '.title' <<<"$cand")"
    allow_pin="$(jq -r '.allow_pin_bump' <<<"$cand")"

    if [[ "$kind" == "pr" && ( "$state" != "OPEN" || "$draft" == "true" || "$base" != "main" ) ]]; then
      skipped_json="$(jq -c --argjson c "$cand" --arg r "not-eligible (state=$state draft=$draft base=$base)" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
      continue
    fi

    # Fetch candidate head into a local FETCH_HEAD commit.
    local fetch_ref
    if [[ "$kind" == "pr" ]]; then
      fetch_ref="pull/${pr}/head"
    else
      fetch_ref="refs/heads/${ref}"
    fi
    if ! git fetch --quiet origin "$fetch_ref"; then
      skipped_json="$(jq -c --argjson c "$cand" --arg r "fetch-failed" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
      pr_comment "$pr" "Integration train skipped PR #${pr}: failed to fetch \`${fetch_ref}\`." "$no_comment"
      continue
    fi
    local head_sha
    head_sha="$(git rev-parse FETCH_HEAD)"

    # Already merged into base? Skip quietly.
    if git merge-base --is-ancestor "$head_sha" HEAD; then
      skipped_json="$(jq -c --argjson c "$cand" --arg r "already-in-main" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
      continue
    fi

    # Enforce AGENTS.md main-only lockfile/baseline rule unless explicitly opted in.
    if [[ "$allow_pin" != "true" ]]; then
      local forbidden=""
      if forbidden="$(touches_main_only_files "$base_sha" "$head_sha")"; then
        echo "train: skipping ${ref} (PR #${pr:-n/a}): modifies main-only file ${forbidden}"
        skipped_json="$(jq -c --argjson c "$cand" --arg r "modifies-main-only:${forbidden}" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
        pr_swap_labels "$pr" "train:ready" "train:conflict" "$no_comment"
        pr_comment "$pr" "Integration train skipped PR #${pr} because it modifies main-only file \`${forbidden}\`. Revert lockfile/baseline bumps in feature lanes (or add label \`train:allow-pin-bump\` for an explicit bootstrap epoch)." "$no_comment"
        continue
      fi
    fi

    local merge_msg
    if [[ "$kind" == "pr" ]]; then
      merge_msg="train: merge PR #${pr} (${ref}) - ${title}"
    else
      merge_msg="train: merge ${ref}"
    fi

    if git merge --no-ff --no-edit -m "$merge_msg" "$head_sha" >/dev/null 2>&1; then
      echo "train: boarded ${ref} (PR #${pr:-n/a}, ${head_sha:0:10})"
      boarded_json="$(jq -c --argjson c "$cand" --arg sha "$head_sha" '. + [$c + {head_sha: $sha}]' <<<"$boarded_json")"
      boarded_so_far=$((boarded_so_far + 1))
    else
      echo "train: merge conflict on ${ref} (PR #${pr:-n/a}); aborting merge and continuing wave"
      git merge --abort >/dev/null 2>&1 || true
      skipped_json="$(jq -c --argjson c "$cand" --arg r "merge-conflict" '. + [$c + {reason: $r}]' <<<"$skipped_json")"
      pr_swap_labels "$pr" "train:ready" "train:conflict" "$no_comment"
      pr_comment "$pr" "Integration train skipped PR #${pr} due to a merge conflict against \`main\` (plus earlier PRs in this wave). Rebase onto \`main\` and re-add \`train:ready\` to board the next train." "$no_comment"
    fi
  done < "$candidates_file"

  local boarded_count train_sha has_work="false" needs_darwin="false"
  boarded_count="$(jq 'length' <<<"$boarded_json")"
  train_sha="$(git rev-parse HEAD)"

  if (( boarded_count > 0 )); then
    has_work="true"
    if wave_needs_darwin "$base_sha" "$train_sha"; then
      needs_darwin="true"
    fi
    if (( no_push == 0 )); then
      git push --force-with-lease origin "HEAD:refs/heads/${train_branch}"
    fi
  fi

  mkdir -p "$(dirname "$manifest")"
  jq -n \
    --arg base_sha "$base_sha" \
    --arg train_branch "$train_branch" \
    --arg train_sha "$train_sha" \
    --argjson has_work "$has_work" \
    --argjson needs_darwin "$needs_darwin" \
    --argjson boarded "$boarded_json" \
    --argjson skipped "$skipped_json" \
    '{
      schema: 1,
      base_sha: $base_sha,
      train_branch: $train_branch,
      train_sha: $train_sha,
      has_work: $has_work,
      needs_darwin: $needs_darwin,
      boarded: $boarded,
      skipped: $skipped
    }' > "$manifest"

  echo "train: assembled ${boarded_count} candidate(s) onto ${train_branch} (${train_sha:0:10}, needs_darwin=${needs_darwin})"

  if [[ -n "$gh_out" ]]; then
    {
      echo "has_work=${has_work}"
      echo "needs_darwin=${needs_darwin}"
      echo "base_sha=${base_sha}"
      echo "train_branch=${train_branch}"
      echo "train_sha=${train_sha}"
      echo "boarded_count=${boarded_count}"
    } >> "$gh_out"
  fi
}

cmd_land() {
  local manifest="" outcome="" mode="land" run_url=""
  local no_push=0 no_comment=0

  while [[ $# -gt 0 ]]; do
    case "$1" in
      --manifest)   manifest="$2"; shift 2 ;;
      --outcome)    outcome="$2"; shift 2 ;;
      --mode)       mode="$2"; shift 2 ;;
      --run-url)    run_url="$2"; shift 2 ;;
      --no-push)    no_push=1; shift ;;
      --no-comment) no_comment=1; shift ;;
      -h|--help)    usage; exit 0 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done

  if [[ -z "$manifest" || ! -f "$manifest" || -z "$outcome" ]]; then
    echo "land requires --manifest <file> and --outcome <success|failure|cancelled>" >&2
    exit 2
  fi

  local base_sha train_branch train_sha
  base_sha="$(jq -r '.base_sha' "$manifest")"
  train_branch="$(jq -r '.train_branch' "$manifest")"
  train_sha="$(jq -r '.train_sha' "$manifest")"

  CLEANUP_TRAIN_BRANCH="$train_branch"
  CLEANUP_NO_PUSH="$no_push"

  local pr_list
  pr_list="$(jq -r '.boarded[] | select(.pr != null) | .pr' "$manifest")"
  local boarded_summary
  boarded_summary="$(jq -r '.boarded[] | "- " + (if .pr != null then "#\(.pr) (`\(.ref)`)" else "`\(.ref)`" end) + " — \(.title)"' "$manifest")"

  if [[ "$outcome" == "success" && "$mode" == "land" ]]; then
    git fetch --quiet origin main "$train_branch" || true
    local current_main
    current_main="$(git rev-parse origin/main)"
    if [[ "$current_main" != "$base_sha" ]]; then
      echo "train: origin/main moved (${base_sha:0:10} -> ${current_main:0:10}) while train was running; leaving train:ready labels for automatic retry" >&2
      for pr in $pr_list; do
        pr_comment "$pr" "Integration train verification **passed** (${run_url}), but \`main\` advanced while the wave was running (\`${base_sha:0:10}\` → \`${current_main:0:10}\`). Keeping \`train:ready\` so the next train rebases and lands it automatically." "$no_comment"
      done
      drain_remaining_queue_if_any "$no_push" "main-moved-retry"
      return 0
    fi
    if (( no_push == 0 )); then
      git push origin "${train_sha}:refs/heads/main"
    fi
    echo "train: fast-forwarded main to ${train_sha:0:10}"
    for pr in $pr_list; do
      pr_swap_labels "$pr" "train:ready" "" "$no_comment"
      pr_swap_labels "$pr" "train:failed" "" "$no_comment"
      pr_swap_labels "$pr" "train:conflict" "" "$no_comment"
      pr_comment "$pr" "Landed on \`main\` as \`${train_sha:0:10}\` via the integration release train (${run_url}).

Boarded in this wave:
${boarded_summary}" "$no_comment"
    done
    drain_remaining_queue_if_any "$no_push" "post-land-queue-drain"
  elif [[ "$outcome" == "success" && "$mode" == "dry-run" ]]; then
    echo "train: dry-run succeeded for ${train_sha:0:10}; main unchanged"
    for pr in $pr_list; do
      pr_comment "$pr" "Integration train **dry-run passed** for wave \`${train_sha:0:10}\` (${run_url}). \`main\` was not modified." "$no_comment"
    done
  elif [[ "$outcome" == "cancelled" ]]; then
    echo "train: verification cancelled (hosted runner capacity drop or run cancellation); preserving train:ready and leaving main at ${base_sha:0:10}"
    for pr in $pr_list; do
      pr_comment "$pr" "Integration train run was **cancelled** before all platforms finished (${run_url}) — typically due to GitHub hosted macOS runner capacity. Keeping \`train:ready\` intact for automatic retry on the next departure." "$no_comment"
    done
    return 1
  else
    echo "train: verification failed (${outcome}); leaving main at ${base_sha:0:10}"
    local count
    count="$(jq '.boarded | length' "$manifest")"
    if [[ "$mode" == "dry-run" ]]; then
      for pr in $pr_list; do
        pr_comment "$pr" "Integration train **dry-run failed** (${run_url}); \`main\` and queue labels were left untouched.

Boarded in this wave:
${boarded_summary}" "$no_comment"
      done
      return 1
    fi

    if (( count <= 1 )); then
      for pr in $pr_list; do
        pr_swap_labels "$pr" "train:ready" "train:failed" "$no_comment"
        pr_comment "$pr" "Integration train verification **failed** (${run_url}); \`main\` was left untouched.

Boarded in this wave:
${boarded_summary}" "$no_comment"
      done
      drain_remaining_queue_if_any "$no_push" "post-single-culprit-eviction"
      return 1
    fi

    # Multi-PR failure: never blanket-poison the entire batch with `train:failed`!
    # 1. Re-check individual PR CI rollups in case an in-flight PR check finished red while
    #    the wave ran. If a subset failed individually, evict ONLY those culprits.
    local culprit_prs=() healthy_targets=()
    while IFS= read -r entry; do
      [[ -z "$entry" ]] && continue
      local e_pr e_ref
      e_pr="$(jq -r '.pr // ""' <<<"$entry")"
      e_ref="$(jq -r '.ref' <<<"$entry")"
      if [[ -n "$e_pr" ]]; then
        local pr_rollup check_sum failed_csv
        pr_rollup="$(gh pr view "$e_pr" --json statusCheckRollup 2>/dev/null | jq -c '.statusCheckRollup // []' 2>/dev/null || echo '[]')"
        check_sum="$(summarize_pr_checks "$pr_rollup")"
        failed_csv="$(jq -r '.failed_checks | join(", ")' <<<"$check_sum")"
        if [[ -n "$failed_csv" ]]; then
          culprit_prs+=("${e_pr}:${failed_csv}")
        else
          healthy_targets+=("$e_pr")
        fi
      else
        healthy_targets+=("$e_ref")
      fi
    done < <(jq -c '.boarded[]' "$manifest")

    if (( ${#culprit_prs[@]} > 0 )); then
      local entry_pair c_pr c_checks
      for entry_pair in "${culprit_prs[@]}"; do
        c_pr="${entry_pair%%:*}"
        c_checks="${entry_pair#*:}"
        echo "train: isolated individual CI failure on PR #${c_pr} (${c_checks}); evicting only #${c_pr}"
        pr_swap_labels "$c_pr" "train:ready" "train:failed" "$no_comment"
        pr_comment "$c_pr" "Integration train wave verification **failed** (${run_url}) and PR #${c_pr}'s individual CI check(s) also failed (\`${c_checks}\`). Evicting PR #${c_pr} as \`train:failed\` while keeping healthy wave mates queued." "$no_comment"
      done
      if (( ${#healthy_targets[@]} > 0 )); then
        local healthy_csv
        healthy_csv="$(IFS=','; echo "${healthy_targets[*]}")"
        for h_item in "${healthy_targets[@]}"; do
          if [[ "$h_item" =~ ^[0-9]+$ ]]; then
            pr_comment "$h_item" "Integration train wave (${run_url}) failed, and culprit PR(s) with individual CI failures were automatically evicted. Keeping \`train:ready\` on PR #${h_item} and dispatching a clean retry wave." "$no_comment"
          fi
        done
        dispatch_followup_train "$healthy_csv" "$no_push" "retry-after-culprit-eviction"
      else
        drain_remaining_queue_if_any "$no_push" "post-culprit-eviction"
      fi
      return 1
    fi

    # 2. All boarded PRs have green/pending individual checks (semantic cross-PR interaction
    #    or cold bootstrap issue). Keep `train:ready` on all of them and automatically bisect
    #    by dispatching the first half of the wave!
    local all_targets=()
    while IFS= read -r tgt; do
      [[ -n "$tgt" ]] && all_targets+=("$tgt")
    done < <(jq -r '.boarded[] | if .pr != null then (.pr | tostring) else .ref end' "$manifest")

    local half=$(( ${#all_targets[@]} / 2 ))
    (( half < 1 )) && half=1
    local first_half=("${all_targets[@]:0:$half}")
    local first_half_csv
    first_half_csv="$(IFS=','; echo "${first_half[*]}")"

    echo "train: multi-candidate wave (${count}) failed without an isolated PR check failure; keeping train:ready and auto-bisecting first half (${first_half_csv})"
    for pr in $pr_list; do
      pr_comment "$pr" "Integration train multi-PR wave (${count} candidates) **failed** (${run_url}). Keeping \`train:ready\` intact and automatically bisecting with sub-wave \`${first_half_csv}\` to land healthy PRs and isolate the culprit.

Boarded in this wave:
${boarded_summary}" "$no_comment"
    done
    dispatch_followup_train "$first_half_csv" "$no_push" "auto-bisect-first-half"
    return 1
  fi
}

cmd_status() {
  echo "=== Queued PRs (train:ready) ==="
  gh pr list --state open --base main --label "train:ready" --limit 50 \
    --json number,title,headRefName,isDraft \
    --template '{{range .}}#{{.number}} [{{.headRefName}}]{{if .isDraft}} (DRAFT){{end}} {{.title}}{{"\n"}}{{else}}(none){{"\n"}}{{end}}'
  echo ""
  echo "=== Blocked / Failed PRs ==="
  gh pr list --state open --base main --label "train:conflict" --limit 20 \
    --json number,title,headRefName \
    --template '{{range .}}#{{.number}} [conflict] {{.headRefName}} — {{.title}}{{"\n"}}{{end}}'
  gh pr list --state open --base main --label "train:failed" --limit 20 \
    --json number,title,headRefName \
    --template '{{range .}}#{{.number}} [failed]   {{.headRefName}} — {{.title}}{{"\n"}}{{end}}'
  echo ""
  echo "=== Recent train runs ==="
  gh run list --workflow integration-train.yml --limit 5 || true
}

cmd_board() {
  local pr="${1:-}"
  if [[ -z "$pr" ]]; then
    echo "Usage: tooling/integration-train.sh board <PR_NUMBER>" >&2
    exit 2
  fi
  pr_swap_labels "$pr" "train:conflict" "train:ready" 0
  pr_swap_labels "$pr" "train:failed" "" 0
  echo "Added train:ready to PR #${pr}"
}

cmd_dispatch() {
  local lanes="" mode="land" platforms="auto"
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --lanes)     lanes="$2"; shift 2 ;;
      --mode)      mode="$2"; shift 2 ;;
      --platforms) platforms="$2"; shift 2 ;;
      -h|--help)   usage; exit 0 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  gh workflow run integration-train.yml \
    -f "lanes=${lanes}" \
    -f "mode=${mode}" \
    -f "platforms=${platforms}"
}

subcmd="${1:-}"
shift || true
case "$subcmd" in
  assemble) cmd_assemble "$@" ;;
  land)     cmd_land "$@" ;;
  status)   cmd_status "$@" ;;
  board)    cmd_board "$@" ;;
  dispatch) cmd_dispatch "$@" ;;
  -h|--help|"") usage ;;
  *) echo "unknown subcommand: $subcmd" >&2; usage; exit 2 ;;
esac
