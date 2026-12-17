#!/usr/bin/env bash
# Build everything `run_benchmarks.py` needs under benchmarks/futhark-compare/build:
# the release Cinch runtime, the three Futhark libraries, and bench_worker.
#
# Futhark comes from nixpkgs (`nix shell nixpkgs#futhark`) unless FUTHARK names a binary.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
build="$here/build"
mkdir -p "$build"

futhark() {
  if [[ -n ${FUTHARK:-} ]]; then "$FUTHARK" "$@"; else nix shell nixpkgs#futhark --command futhark "$@"; fi
}

cargo build --release --manifest-path "$root/seed/runtime/Cargo.toml"
runtime="$root/seed/runtime/target/release/libcinchruntime.a"

cc="${CC:-clang}"
case "$(uname -s)" in
  Darwin) opencl=(-framework OpenCL); shared=(-dynamiclib); ext=dylib; sys=(-liconv -lresolv) ;;
  *) opencl=(-lOpenCL); shared=(-shared -fPIC); ext=so; sys=(-lm -lpthread -ldl) ;;
esac

for backend in c multicore opencl; do
  case "$backend" in
    c) name=fut_c; libs=() ;;
    multicore) name=fut_mc; libs=(-lpthread) ;;
    opencl) name=fut_ocl; libs=("${opencl[@]}") ;;
  esac
  if [[ ! -f "$build/lib$name.$ext" || "$here/workloads.fut" -nt "$build/lib$name.$ext" ]]; then
    futhark "$backend" --library "$here/workloads.fut" -o "$build/$name"
    "$cc" -O3 -w "${shared[@]}" "$build/$name.c" "${libs[@]}" -lm -o "$build/lib$name.$ext"
  fi
done

"$cc" -O3 -I"$root/examples/gpu-pipeline" "$here/bench_worker.c" "$runtime" "${sys[@]}" -lm \
  -o "$build/bench_worker"
echo "built $build/bench_worker"
