"""Re-time verified CT-210 binaries without rebuilding or training."""
import argparse
import json
from pathlib import Path
import random
import statistics

from bench_cold import verify
from callback_benchmark import digest, sample
from cold_workload import validate, GROUPS


def measure(work, samples, seed):
    rows = json.loads((work / 'report.json').read_text())['results']
    verify(rows, True)
    rng = random.Random(seed)
    results = {}
    for case in sorted({k.split('.')[0] for k in rows}):
        stem = case.split('-', 1)[1]
        count = 65_537 if stem in GROUPS else 1_000_001
        modes = ['stock', 'pgo', 'guided', 'scalar', 'machine']
        for mode in modes:
            key = f'{case}.{mode}'
            if digest(work / key / 'bench') != rows[key]['binary_sha256']:
                raise ValueError(f'{key}: changed executable')
        times = []
        for i in range(-2, samples):
            row = {}
            for mode in rng.sample(modes, len(modes)):
                path = work / f'{case}.{mode}'
                row[mode] = sample(path, count, stem, False, 'BOOLEAN_COUNT', validate) / count
            if i >= 0:
                times.append(row)
        medians = {m: statistics.median(t[m] for t in times) for m in modes}
        paired = {m: statistics.quantiles([100 * (t[m] / t['pgo'] - 1) for t in times],
                                          n=4, method='inclusive') for m in modes}
        print(stem, {k: round(v, 3) for k, v in medians.items()}, flush=True)
        results[stem] = dict(count=count, samples_ns=times, medians=medians,
                             paired_change_vs_pgo_quartiles_pct=paired)
    (work / f'resample-{seed}.json').write_text(json.dumps(results, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('work', type=Path)
    parser.add_argument('--samples', type=int, default=41)
    parser.add_argument('--seed', type=int, default=214)
    args = parser.parse_args()
    measure(args.work.resolve(), args.samples, args.seed)
