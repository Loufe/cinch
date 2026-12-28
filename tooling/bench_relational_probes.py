#!/usr/bin/env python3
"""Measure a fixed hit/miss mix under one or more Stage 3 compilers.

Run from the root with an existing bootstrap base, e.g.
  python3 tooling/bench_relational_probes.py build/modules/cinch
"""
import argparse
import json
import os
from pathlib import Path
import resource
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
MODULES = ["data/query", "data/table", "data/finite", "meta/ast", "meta/compiler", "meta/derive", "meta/derive/eq"]


def child_cpu_ms():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return 1000 * (usage.ru_utime + usage.ru_stime)


def measure(compiler, base, clang, runs):
    manifest = base / "base-objects.json"
    objects = json.loads(manifest.read_text())
    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "Main.cinch"
        ir = source.with_suffix(".ll")
        binary = source.with_suffix(".exe")
        with source.open("w") as out:
            for name in MODULES:
                print(f"-- source: prelude/{name}.cinch", file=out)
                print((ROOT / "packages/stdlib" / (name + ".cinch")).read_text(), file=out)
            print("-- source: Main.cinch", file=out)
            print((ROOT / "benchmarks/stdlib/relational-probes.cinch").read_text(), file=out)
        start = time.monotonic()
        result = subprocess.run([compiler, "--emit-ir-only", "--interfaces", base / "base.cpk",
                                 "--objects", manifest, source, ir])
        if result.returncode:
            raise SystemExit(Path(str(ir) + ".diagnostics").read_text())
        seconds = time.monotonic() - start
        subprocess.run([clang, "-O2", "-Wno-override-module",
                        *(["-no-pie"] if sys.platform == "linux" else []), ir,
                        objects["object"], objects["runtime_archive"], "-o", binary,
                        "-ldl", "-lm", "-pthread"], check=True)
        stats = subprocess.run([binary], check=True, text=True, capture_output=True,
                               env=dict(os.environ, CINCH_ALLOC_STATS="1", CINCH_LEAK_CHECK="1"))
        elapsed, cpu = [], []
        for _ in range(runs):
            before = child_cpu_ms()
            start = time.monotonic_ns()
            subprocess.run([binary], check=True)
            cpu.append(child_cpu_ms() - before)
            elapsed.append((time.monotonic_ns() - start) / 1e6)
        calls = [line for line in ir.read_text().splitlines() if " call " in line]
        return dict(compiler=str(compiler), emit_seconds=seconds, runs=runs,
                    median_ms=statistics.median(elapsed), median_cpu_ms=statistics.median(cpu),
                    allocation_stats=stats.stderr.splitlines(),
                    fused=any("query.one$2dby$2dindex" in line for line in calls),
                    indexed_member=any("table.member$2dindex" in line for line in calls))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", nargs="+", type=Path)
    parser.add_argument("--base", type=Path, default=ROOT / "build/bootstrap/stage2")
    parser.add_argument("--clang", default=os.environ.get("CINCH_CLANG", "clang"))
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    for path in args.compiler:
        print(json.dumps(measure(path.resolve(), args.base, args.clang, args.runs)), flush=True)
