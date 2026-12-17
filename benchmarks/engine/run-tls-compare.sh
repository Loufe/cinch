#!/usr/bin/env bash
# TLS 1.3 record seal + open: Cinch against aws-lc-rs, ring, CryptoKit and node:crypto.
#
# Builds every arm, then runs them interleaved for ROUNDS rounds (default 5) so
# no arm owns a quiet or a noisy stretch of the machine. Each arm prints seven
# timed runs per suite per round; the report is the median over all of them.
#
# usage: run-tls-compare.sh [--rounds N] [--out report.json]
# env:   CINCH (compiler, default seed/target/release/cinch), CC (default clang)
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
build="$here/build/tls-compare"
rounds=5
out=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --rounds) rounds="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    *) echo "usage: $0 [--rounds N] [--out report.json]" >&2; exit 2 ;;
  esac
done
cinch="${CINCH:-$root/seed/target/release/cinch}"
cc="${CC:-clang}"
mkdir -p "$build"

cargo build --release --manifest-path "$root/seed/runtime/Cargo.toml"
cp "$here/tls-aead-bench.cinch" "$build/Main.cinch"
# Whole-program IR, so the record path and the AEAD kernels are optimised together.
(cd "$build" && CINCH_BASE_ARTIFACT=0 "$cinch" emit-ir Main.cinch -o cinch.ll)
case "$(uname -s)" in
  Darwin) sys=(-liconv -lresolv) ;;
  *) sys=(-lm -lpthread -ldl) ;;
esac
"$cc" -O3 -w "$build/cinch.ll" "$root/seed/runtime/target/release/libcinchruntime.a" "${sys[@]}" -o "$build/cinch-arm"
cargo build --release --manifest-path "$here/tls-compare/Cargo.toml"

arms=("cinch:$build/cinch-arm" "aws-lc-rs:$here/tls-compare/target/release/tls-compare aws-lc-rs" "ring:$here/tls-compare/target/release/tls-compare ring")
if command -v swiftc >/dev/null && [[ "$(uname -s)" == Darwin ]]; then
  swiftc -O "$here/tls-compare/cryptokit-arm.swift" -o "$build/cryptokit-arm"
  arms+=("cryptokit:$build/cryptokit-arm")
fi
if command -v node >/dev/null; then
  arms+=("node:node $here/tls-compare/node-arm.mjs")
fi

raw="$build/raw.txt"
: > "$raw"
{ date -u '+%Y-%m-%dT%H:%M:%SZ'; uname -a; uptime; } > "$build/host.txt"
for ((r = 1; r <= rounds; r++)); do
  for arm in "${arms[@]}"; do
    name="${arm%%:*}"
    cmd="${arm#*:}"
    # The Cinch arm prints no lib= field and counts allocations; normalise.
    env -u CINCH_CPU_FEATURES $cmd | sed "s/^suite=/lib=$name suite=/" | sed "s/$/ round=$r/" >> "$raw"
  done
done
uptime >> "$build/host.txt"

# 2,000 records x 16,384 bytes, sealed and opened: 65,536,000 bytes per run.
report="$(awk '
  { lib=""; suite=""; ns=0; allocs=""; rc=""
    for (i = 1; i <= NF; i++) { split($i, kv, "=")
      if (kv[1]=="lib") lib=kv[2]; if (kv[1]=="suite") suite=kv[2]; if (kv[1]=="ns") ns=kv[2]
      if (kv[1]=="allocs") allocs=kv[2]; if (kv[1]=="rc") rc=kv[2] }
    if (allocs != "" && (allocs != 0 || rc != 0)) { print "allocation in the Cinch hot loop: " $0 > "/dev/stderr"; bad=1 }
    key = suite "\t" lib; n[key]++; v[key, n[key]] = 65536000 / ns }
  END {
    if (bad) exit 1
    for (key in n) { m = n[key]
      for (i = 1; i <= m; i++) a[i] = v[key, i]
      for (i = 2; i <= m; i++) { x = a[i]; for (j = i - 1; j >= 1 && a[j] > x; j--) a[j + 1] = a[j]; a[j + 1] = x }
      med = (m % 2) ? a[(m + 1) / 2] : (a[m / 2] + a[m / 2 + 1]) / 2
      printf "%s\t%.2f\t%.2f\t%.2f\t%d\n", key, med, a[1], a[m], m } }' "$raw" | sort -t$'\t' -k1,1 -k3,3gr)"
printf '%-18s %-10s %8s %8s %8s %5s\n' suite lib median min max runs
printf '%s\n' "$report" | awk -F'\t' '{ printf "%-18s %-10s %8s %8s %8s %5s\n", $1, $2, $3, $4, $5, $6 }'
if [[ -n "$out" ]]; then
  printf '%s\n' "$report" | jq -R -s --rawfile host "$build/host.txt" --argjson rounds "$rounds" '
    {unit: "decimal GB/s", workload: "2,000 TLS 1.3 records of 16,384 bytes, seal + open in place, per run",
     rounds: $rounds, host: $host,
     results: [split("\n")[] | select(length > 0) | split("\t")
       | {suite: .[0], lib: .[1], median: (.[2] | tonumber), min: (.[3] | tonumber), max: (.[4] | tonumber), runs: (.[5] | tonumber)}]}' > "$out"
fi
