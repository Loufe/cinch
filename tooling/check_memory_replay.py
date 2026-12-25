"""Cross-check a completed CT-209 training run with a rebuilt provider."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import json
import os
import random
import statistics
import sys

from callback_benchmark import ROOT, run, sample
from bench_memory_context import MODES, providers, check_traffic
import memory_context as mc
import memory_workload as workload


def measure_cost(root):
    rng = random.Random(277)
    data = {}
    count = 300_001
    for case in ('shared', 'renamed', 'inverted', 'double'):
        times = []
        for rep in range(103):
            row = {}
            for mode in rng.sample(['stock', 'train'], 2):
                work = root / f'candidate-{case}.{mode}'
                row[mode] = sample(work, count, case, False, 'BOOLEAN_COUNT', workload.validate) / count
            if rep >= 2:
                times.append(row)
        data[case] = times
        ratios = [(t['train'] / t['stock'] - 1) * 100 for t in times]
        print(case, 'paired overhead (%)', round(statistics.median(ratios), 2),
              'quartiles', [round(q, 2) for q in statistics.quantiles(ratios)])
    (root / 'profile-cost.json').write_text(json.dumps(data, indent=2) + '\n')


def stress(root):
    env = dict(os.environ, CINCH_RC_DEBUG='1', CINCH_ALLOC_STATS='1', CINCH_LEAK_CHECK='1')
    for case in workload.CASES:
        for mode in MODES:
            work = root / f'candidate-{case}.{mode}'
            for count in (0, 1, 63, 64, 65, 127, 128, 129, 65536):
                proc = run(work, './bench', env=dict(env, BOOLEAN_COUNT=str(count)))
                if 'leaked=0' not in proc.stderr or not workload.validate(
                        case, count, list(map(int, proc.stdout.split()))[1:]):
                    raise RuntimeError(f'{work}: RC debug failure at {count}')
                check_traffic(case, mode, count, proc.stderr)
    print('RC debug boundary checks passed')


def replay(root, stage):
    trained = root / 'candidate-shared.train'
    original = (trained / 'original.ll').read_text()
    profile = (trained / 'training.profile').read_text()
    inputs = providers(trained)
    changed = root / 'replacement-shared'
    changed.mkdir(exist_ok=True)
    (changed / 'Main.cinch').write_text(workload.source('shared'))
    replacement = providers(changed)
    if mc.specialize(original, profile, providers=inputs) == original:
        raise RuntimeError('positive replay failed')

    def check(work, case):
        current = (work / 'bench.ll').read_text()
        if all(a.read_bytes() == b.read_bytes() for a, b in zip(inputs, replacement)):
            raise RuntimeError('provider did not change')
        # Isolate a provider mismatch even if the client also changed.
        for ir, data, artifacts in [
            (original, None, inputs),
            (original, profile, replacement),
            (original, profile, (inputs[0], replacement[1])),
            (original, profile, (replacement[0], inputs[1])),
            (original, profile, ()),
            (current, profile, replacement),
            (workload_ir(root, 'renamed'), profile, inputs),
        ]:
            if mc.read_profile(ir, mc.analyze(ir), data, artifacts) is not None:
                raise RuntimeError('accepted stale data')
            if mc.specialize(ir, data, providers=artifacts) != ir:
                raise RuntimeError('replay changed fallback')
        return []

    def provider():
        return workload.provider_source().replace(
            'v.saved.second v.saved.fourth', 'v.saved.fourth v.saved.second')

    with ExitStack() as stack:
        build = workload.layered_builder(stack, True, provider, check)
        flags = ('-Wl,--gc-sections',) if sys.platform.startswith('linux') else ()
        build(changed, stage, stage / 'cinch', flags, case='shared')
    for count in (0, 1, 63, 64, 65, 257, 65536):
        trace = sample(changed, count, 'shared', True, 'BOOLEAN_COUNT', workload.validate)
        check_traffic('shared', 'stock', count, trace)
    print('Replay checks passed. Client IR identical after provider rebuild:',
          (changed / 'bench.ll').read_text() == original)


def workload_ir(root, case):
    return (root / f'candidate-{case}.train' / 'original.ll').read_text()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--work', type=Path, default=ROOT / 'build/memory-context')
    parser.add_argument('--stage', type=Path, default=ROOT / 'build/bootstrap/stage3')
    parser.add_argument('--profile-cost', action='store_true',
                        help='also sample paired overhead of instrumentation')
    args = parser.parse_args()
    os.environ.pop('CINCH_MEMORY_PROFILE', None)
    if args.profile_cost:
        measure_cost(args.work.resolve())
    stress(args.work.resolve())
    replay(args.work.resolve(), args.stage.resolve())
