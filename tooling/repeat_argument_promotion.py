#!/usr/bin/env python3
"""Repeat paired CT-206 timings without recompilation or competing build jobs."""
import argparse
import json
from pathlib import Path
import random
import statistics

from bench_argument_promotion import CASES, source, validate
from callback_benchmark import digest, sample


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--count", type=int, default=5_000_000)
    parser.add_argument("--samples", type=int, default=41)
    parser.add_argument("--shuffle-seed", type=int, default=2206)
    args = parser.parse_args()
    if args.samples < 1 or not 1 <= args.count <= 2**61:
        parser.error("invalid sample or callback count")
    work = args.work.resolve()
    data = json.loads((work / "report.json").read_text())
    rows = data["results"]
    jobs, times = [], {}
    for case in CASES:
        for label in ("baseline", "candidate"):
            key = f"{label}-{case}"
            path = work / key
            row = rows[key]
            if ((path / "Main.cinch").read_text() != source(case)
                    or digest(path / "Main.cinch") != row["source_sha256"]
                    or digest(path / "bench") != row["binary_sha256"]):
                raise ValueError(f"{key}: changed since paired build")
            jobs.append((key, path, case))
            times[key] = []
    rng = random.Random(args.shuffle_seed)
    for i in range(-2, args.samples):
        rng.shuffle(jobs)
        for key, path, case in jobs:
            ns = sample(path, args.count, case, False, "BOOLEAN_COUNT", validate)
            if i >= 0:
                times[key].append(ns)
    result = dict(report_sha256=digest(work / "report.json"), count=args.count,
                  shuffle_seed=args.shuffle_seed, samples_ns=times)
    (work / "repeat.json").write_text(json.dumps(result, indent=2) + "\n")
    for key, values in times.items():
        median = statistics.median(values)
        mad = statistics.median(abs(x - median) for x in values)
        print(key, f"{median / args.count:.3f} ns/callback, MAD {mad / args.count:.3f}")


if __name__ == "__main__":
    main()
