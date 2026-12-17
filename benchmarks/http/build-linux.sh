#!/usr/bin/env bash
# Cross-build benchmarks/http/server.cinch for x86_64 Linux on a Mac and link it
# on the benchmark host, which has no global toolchain.
#
#   benchmarks/http/build-linux.sh [host]        (default host: nixos.local)
#
# The seed emits whole-program IR for the target, clang compiles it to an ELF
# object here, and the host links it against the target runtime archive with a
# gcc from nixpkgs. The result is ~/cinch-http/server on the host.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
host="${1:-nixos.local}"
target=x86_64-unknown-linux-gnu
out="$here/build/linux"
mkdir -p "$out"

cinch="${CINCH:-$root/seed/target/release/cinch}"
[[ -x $cinch ]] || cargo build --release --manifest-path "$root/seed/Cargo.toml" --bin cinch

cargo rustc --release --lib --crate-type staticlib --target "$target" \
  --manifest-path "$root/seed/runtime/Cargo.toml"
runtime="$root/seed/runtime/target/$target/release/libcinchruntime.a"

# The base artifact covers the host target only, so emit the whole program.
CINCH_BASE="${CINCH_BASE:-$root/packages/stdlib}" CINCH_BASE_ARTIFACT=0 \
  "$cinch" emit-ir "$here/server.cinch" --target "$target" -o "$out/server.ll"

# LLVM 18 to 21 use ZMM registers only when `evex512` accompanies an AVX-512 feature.
perl -pi -e 's/("target-features"="(?![^"]*evex512)[^"]*avx512[^"]*)"/$1,+evex512"/' "$out/server.ll"

clang --target="$target" -O3 -march=x86-64-v3 -c "$out/server.ll" -o "$out/server.o"

ssh "$host" 'mkdir -p ~/cinch-http'
scp -q "$out/server.o" "$runtime" "$host:cinch-http/"
ssh "$host" 'cd ~/cinch-http && nix shell nixpkgs#gcc -c gcc -O2 -no-pie server.o libcinchruntime.a -lpthread -ldl -lm -o server && ls -la server'
