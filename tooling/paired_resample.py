"""Re-time paired benchmark artifacts in isolation, checking every execution."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import random
import statistics
import tempfile

from callback_benchmark import digest, sample

WARMUPS = 2


def prepare(root, tmp, rows, cases):
    jobs = {}
    for label, row in rows.items():
        side, case = label.split("-", 1)
        if cases and case not in cases:
            continue
        if side not in ("baseline", "candidate") or not case or Path(label).name != label:
            raise ValueError(f"unexpected benchmark label {label!r}")
        work = tmp / label
        work.mkdir()
        binary = work / "bench"
        saved = root / label / "bench"
        content = saved.read_bytes() if saved.exists() else gzip.decompress(saved.with_suffix(".gz").read_bytes())
        binary.write_bytes(content)
        if digest(binary) != row["binary_sha256"]:
            raise RuntimeError(f"{label}: stale executable")
        binary.chmod(0o700)
        jobs.setdefault(case, {})[side] = work
    if not jobs or (cases and set(cases) != set(jobs)):
        raise ValueError(f"missing cases: {sorted(set(cases) - set(jobs))}")
    for case, builds in jobs.items():
        if set(builds) != {"baseline", "candidate"}:
            raise RuntimeError(f"{case}: expected paired builds")
        if rows[f"baseline-{case}"]["source_sha256"] != rows[f"candidate-{case}"]["source_sha256"]:
            raise RuntimeError(f"{case}: mismatched paired sources")
    return jobs


def resample_pairs(root, counts, samples, seed, cases, configure):
    if samples < 2 or not counts or len(set(counts)) != len(counts) or not all(0 < n <= 2**61 for n in counts):
        raise ValueError("need at least two samples and distinct positive counts up to 2^61")
    source = (root / "report.json").read_bytes()
    data = json.loads(source)
    rows = data["results"]
    unit, count_env, validate, env = configure(data)
    rng = random.Random(seed)
    report = dict(seed=seed, warmups=WARMUPS, timed_unit=unit, environment=env,
                  report_sha256=hashlib.sha256(source).hexdigest(), binaries={}, results={})
    with tempfile.TemporaryDirectory() as tmp:
        jobs = prepare(root, Path(tmp), rows, cases)
        for case, builds in jobs.items():
            report["binaries"][case] = {side: rows[f"{side}-{case}"]["binary_sha256"] for side in builds}
            result = {}
            report["results"][case] = result
            for n in counts:
                timings = []
                for i in range(-WARMUPS, samples):
                    pair = {}
                    # Dict insertion order records actual execution order in JSON.
                    for side in rng.sample(list(builds), 2):
                        elapsed = sample(builds[side], n, case, False, count_env, validate, extra_env=env)
                        if elapsed == 0:
                            raise RuntimeError(f"{side}-{case}: zero elapsed time for n={n}")
                        pair[side] = elapsed / n
                    if i >= 0:
                        timings.append(pair)
                medians = {k: statistics.median(t[k] for t in timings) for k in builds}
                changes = [100 * (t["candidate"] / t["baseline"] - 1) for t in timings]
                quartiles = statistics.quantiles(changes, n=4, method="inclusive")
                result[n] = dict(samples_ns=timings, medians=medians, change_pct=quartiles)
                print(case, n, round(medians["baseline"], 3), round(medians["candidate"], 3),
                      [round(x, 2) for x in quartiles], flush=True)
    (root / f"resample-{seed}.json").write_text(json.dumps(report, indent=2) + "\n")
    return report


def cli(description, resample, seed):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("work", type=Path)
    parser.add_argument("--counts", type=int, nargs="+", default=[100_001, 1_000_001])
    parser.add_argument("--samples", type=int, default=41)
    parser.add_argument("--seed", type=int, default=seed)
    parser.add_argument("--case", action="append", default=[], help="select a paired case (repeatable)")
    args = parser.parse_args()
    resample(args.work.resolve(), args.counts, args.samples, args.seed, args.case)
