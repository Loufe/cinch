#!/usr/bin/env python3
"""Measure LLVM called-value propagation on saved Stage 3 callback workloads.

Pass directories produced by callback_benchmark.py. Compile exactly the saved
candidate IR at every threshold. Rotate the first flag per round. Keep actual
callees, text size, all compile samples and complete object hashes. Reuse
the original runtime observations only for byte-identical objects.
"""
import argparse
import json
from pathlib import Path
import re
import statistics
import tempfile
import time

from callback_benchmark import CLANG, digest, rotated, run, text_bytes


def annotations(ir):
    nodes = dict(re.findall(r"^!(\d+) = !\{([^\n]*)\}", ir, re.M))
    sites = []
    for line in ir.splitlines():
        if line.startswith("define "):
            function = line.split("@", 1)[1].split("(", 1)[0].strip('"')
        if ", !callees !" in line:
            node = re.search(r", !callees !(\d+)", line)[1]
            sites.append(dict(function=function, call=line.strip(), targets=nodes[node].split(", ")))
    return sites


def sweep(directory, thresholds, rounds):
    original = json.loads((directory / "report.json").read_text())
    if original["clang"] != run(directory, CLANG, "--version").stdout.splitlines()[0]:
        raise ValueError(f"{directory}: compiler version changed")
    results = {}
    for key, row in original["results"].items():
        if not key.startswith("candidate-"):
            continue
        source = directory / key / "bench.ll"
        if digest(source) != row["raw"]["sha256"]:
            raise ValueError(f"{source}: changed since benchmark")
        variants = {"default": []}
        variants.update({str(n): ["-mllvm", f"-cvp-max-functions-per-value={n}"] for n in thresholds})
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = {}
            for name in variants:
                work = root / name
                work.mkdir()
                (work / "bench.ll").write_bytes(source.read_bytes())
                data[name] = dict(compile_ns=[])
            for i in range(rounds):
                for name, flags in rotated(list(variants.items()), i):
                    work = root / name
                    start = time.perf_counter_ns()
                    run(work, CLANG, "-O2", *flags, "-c", "bench.ll", "-o", "bench.o")
                    data[name]["compile_ns"].append(time.perf_counter_ns() - start)
            for name, flags in variants.items():
                work = root / name
                run(work, CLANG, "-O2", *flags, "-S", "-emit-llvm", "bench.ll", "-o", "optimized.ll")
                ir = (work / "optimized.ll").read_text()
                obj = work / "bench.o"
                data[name].update(object_sha256=digest(obj), sites=annotations(ir),
                                  text_bytes=text_bytes(work),
                                  median_ms=statistics.median(data[name]["compile_ns"]) / 1e6)
            if data["default"]["object_sha256"] != digest(source.with_suffix(".o")):
                raise ValueError(f"{source}: default compile differs from original")
            results[key] = data
            for name, d in data.items():
                print(directory.name, key, name, [len(site["targets"]) for site in d["sites"]],
                      d["text_bytes"], round(d["median_ms"], 2),
                      "same" if d["object_sha256"] == data["default"]["object_sha256"] else "changed")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", nargs="+", type=Path)
    parser.add_argument("--thresholds", nargs="+", type=int, default=[4, 8, 16, 32])
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if min(args.rounds, *args.thresholds) < 1:
        parser.error("thresholds and rounds must be positive")
    results = {str(d): sweep(d.resolve(), args.thresholds, args.rounds) for d in args.work}
    args.out.write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
