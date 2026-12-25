"""CT-209. Compare stock, instrumented, feedback-directed and static builds.

python3 tooling/bench_memory_context.py --builds 3 --samples 15 --shuffle-seed 209
"""
from contextlib import ExitStack
import argparse
import os
import re
import sys

from callback_benchmark import CLANG, DATA, benchmark, digest, run
import memory_context as mc
import memory_workload as workload

MODES = ('train', 'stock', 'guided', 'static')
TRAIN = 65_536


def providers(work):
    folder = work.parent / (work.name.split('-', 1)[0] + '-provider')
    return folder / 'layer.cpk', folder / 'provider.o'


def transform(work, case):
    stem, mode = case.split('.')
    path = work / 'bench.ll'
    ir = path.read_text()
    (work / 'original.ll').write_text(ir)
    if mode == 'train':
        path.write_text(mc.instrument(ir))
        (work / 'counts.c').write_text(mc.counters(ir, providers(work)))
        run(work, CLANG, '-std=c11', '-O2', '-c', 'counts.c', '-o', 'counts.o')
        return ['counts.o']
    if mode == 'guided':
        profile = (work.with_suffix('.train') / 'training.profile').read_text()
        path.write_text(mc.specialize(ir, profile, providers=providers(work)))
    if mode == 'static':
        path.write_text(mc.specialize(ir, static=True))
    return []


def builder(stack, fresh):
    compile_case = workload.builder(stack, fresh=fresh, transform=transform)

    def build(work, *args, case, **options):
        record = compile_case(work, *args, case=case, **options)
        record['transformed_sha256'] = digest(work / 'bench.ll')
        stem, mode = case.split('.')
        if mode == 'train':
            profile = work / 'training.profile'
            profile.write_text('')
            env = dict(os.environ, CINCH_MEMORY_PROFILE=str(profile),
                       CINCH_LEAK_CHECK='1', BOOLEAN_COUNT=str(TRAIN))
            proc = run(work, './bench', env=env)
            if 'leaked=0' not in proc.stderr or not workload.validate(
                    stem, TRAIN, list(map(int, proc.stdout.split()))[1:]):
                raise RuntimeError(f'{stem}: training failed')
            ir = (work / 'original.ll').read_text()
            sites = mc.analyze(ir)
            counts = mc.read_profile(ir, sites, profile.read_text(), providers(work))
            expected = {
                'unknown': [1024], 'manual': [1024],
                'double': [512, 512, 64512]
            }.get(stem, [1024, 64512])
            if not counts or sorted(counts) != expected:
                raise RuntimeError(f'{stem}: wrong site frequencies {counts}')
            record['sites'] = [dict(caller=s.caller, target=s.factory.name,
                                    local=s.local, calls=n, payload_bytes=n*s.size)
                               for s, n in zip(sites, counts)]
        return record
    return build


def metrics(ir):
    return dict(clones=len(re.findall(r'^define .*@__cinch_memory_worker_', ir, re.M)),
                counters=ir.count('atomicrmw add ptr getelementptr'),
                constructors=len(re.findall(r'call .*@cinch.typed.alloc.ctor', ir)))


def check_traffic(case, mode, n, trace):
    cold = n // (128 if case == 'double' else 64)
    if case == 'inverted':
        cold = n - cold
    local = n - cold
    if mode == 'static' or case == 'manual':
        local = 0
    elif mode == 'guided' and case != 'inverted':
        local = n // 64 - cold
    blocks, size = 4 * cold + local, 160 * cold + 40 * local
    if case == 'unknown':
        blocks, size = 4 * cold + 2 * (n - cold), 160 * cold + 64 * (n - cold)
    actual = dict(re.findall(r'([a-z-]+)=(\d+)', trace))
    expected = {'header-blocks': blocks, 'header-bytes': size, 'freed': blocks, 'live': 0}
    if any(actual.get(key) != str(value) for key, value in expected.items()):
        raise RuntimeError(f'{case}.{mode} count {n}: expected {expected}, got {trace}')


def verify(rows, _):
    for case in workload.CASES:
        group = {mode: rows[f'candidate-{case}.{mode}'] for mode in MODES}
        if len({b['emitted_sha256'] for r in group.values() for b in r['builds']}) != 1:
            raise RuntimeError(f'{case}: different input IR')
        for mode, row in group.items():
            if any(b['transformed_sha256'] != row['raw']['sha256'] for b in row['builds']):
                raise RuntimeError(f'{case}: nondeterministic {mode}')
            for n, trace in row['allocation_checks'].items():
                check_traffic(case, mode, int(n), trace)
            local = int(case not in ('manual', 'unknown'))
            expected = {'static': local + (case == 'double'),
                        'guided': local * (case != 'inverted')}.get(mode, 0)
            if row['raw']['clones'] != expected:
                raise RuntimeError(f'{case}: {mode} expected {expected} clones')
            if not expected and mode != 'train' and row['raw'] != group['stock']['raw']:
                raise RuntimeError(f'{case}: changed fallback')
        if group['stock']['allocation_checks'] != group['train']['allocation_checks']:
            raise RuntimeError(f'{case}: instrumentation changed allocator traffic')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fresh-client', action='store_true')
    os.environ.pop('CINCH_MEMORY_PROFILE', None)
    with ExitStack() as stack:
        benchmark(description=__doc__, name='memory-context',
                  cases=[f'{case}.{mode}' for case in workload.CASES for mode in MODES],
                  source=lambda case: workload.source(case.split('.')[0]),
                  metrics=metrics, verify=verify, driver=DATA / 'boolean-dispatch.c',
                  link_flags=('-Wl,--gc-sections',) if sys.platform.startswith('linux') else (),
                  count_env='BOOLEAN_COUNT',
                  validate=lambda case, n, outputs: workload.validate(case.split('.')[0], n, outputs),
                  parser=parser, builder_factory=lambda args: builder(stack, args.fresh_client))
