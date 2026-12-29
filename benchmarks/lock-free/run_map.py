"""Measure checked concurrent reads and replacements in prepopulated maps."""
import argparse
import json
import os
from pathlib import Path
import random
import shutil
import subprocess

from run import HERE, LANGUAGES, MODULES, REGIMES, build_native, digest, sample_times


def build_references(out, phmap):
    def run(*cmd):
        subprocess.run(cmd, check=True, cwd=out, timeout=600)

    run("clang++", "-std=c++17", "-O3", "-DNDEBUG", "-pthread", "-I", phmap,
        HERE / "map.cpp", "config.o", "window.o", "-o", "cpp")
    run("cargo", "rustc", "--release", "--locked", "--manifest-path", HERE / "map/Cargo.toml",
        "--target-dir", out / "target", "--", "-C", f"link-arg={out / 'config.o'}",
        "-C", f"link-arg={out / 'window.o'}")
    shutil.copy(out / "target/release/word-reference", out / "rust")


def samples(out, count, runs):
    rng = random.Random(675)
    for workers, private in REGIMES:
        env = dict(os.environ, CINCH_THREADS=str(workers), WORD_THREADS=str(workers),
                   WORD_PRIVATE=str(int(private)), WORD_COUNT=str(count))
        key = f"map-{workers}-{'private' if private else 'shared'}"
        sample_times(out, key, env, rng, runs, workers * count, "operations")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--phmap", type=Path, required=True, help="parallel-hashmap root")
    parser.add_argument("--count", type=int, default=1_000_000)
    parser.add_argument("--runs", type=int, default=21)
    args = parser.parse_args()
    if not 0 < args.count < 2**32 or args.runs < 1:
        parser.error("require positive runs and count in [1, 2^32)")
    out, stage, phmap = args.out.resolve(), args.stage.resolve(), args.phmap.resolve()
    out.mkdir(parents=True, exist_ok=False)
    build_native(stage, out, "word-map")
    build_references(out, phmap)
    receipt = dict(count=args.count, runs=args.runs, compiler=digest(stage / "cinch"),
                   source=digest(MODULES / "word-map.cinch"),
                   references={"dashmap_lock": digest(HERE / "map/Cargo.lock"),
                               "phmap": digest(phmap / "parallel_hashmap/phmap.h")},
                   binaries={e: digest(out / e) for e in LANGUAGES})
    (out / "config.json").write_text(json.dumps(receipt, indent=2) + "\n")
    samples(out, args.count, args.runs)


if __name__ == "__main__":
    main()
