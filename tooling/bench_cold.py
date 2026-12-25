"""CT-210. Compare LLVM hot/cold splitting and scalar outlining with matched feedback."""
import argparse
from contextlib import ExitStack
import os
import re

from callback_benchmark import CLANG, DATA, benchmark, digest, run
import cold_machine
import cold_profile as profile
import cold_workload as workload


def builder(stack, args):
    compile_case = workload.builder(stack, fresh=args.fresh_client)
    version = [run(DATA, tool, '--version').stdout.splitlines()[0]
               for tool in (CLANG, 'opt', 'llvm-profdata')]

    def build(work, stage, compiler, link_flags, *, case, **options):
        stem, mode = case.split('.')
        folder = work.with_suffix('.train')
        key = None

        def configure(path, provider):
            nonlocal key
            key = profile.identity(path, provider, version)
            return profile.apply(path, mode, folder, key)

        if mode == 'train':
            link_flags = (*link_flags, profile.GENERATE)
        record = compile_case(work, stage, compiler, link_flags, case=case, clang_flags=configure)
        if mode == 'train':
            record['training'] = profile.train(work, key, lambda n, values: workload.validate(stem, n, values))
        elif mode not in ('stock', 'split') and profile.replay(folder, key) is None:
            raise RuntimeError(f'{case}: stale feedback')
        record['input_sha256'] = digest(work / 'bench.ll')
        symbol = 'cinch.typed.m.Main.' + ('advance' if stem == 'renamed' else 'step')
        if stem in workload.GROUPS:
            symbol = 'cinch.typed.m.Main.probe0'
        record['machine'] = cold_machine.inspect(work, symbol)
        return record
    return build


def metrics(ir):
    return dict(helpers=len(re.findall(r'^define .*\.cold\.\d+\(', ir, re.M)),
                weights=ir.count('!"branch_weights"'))


def verify(rows, strict):
    for stem in (*workload.CASES, *workload.GROUPS):
        group = {name.split('.')[1]: row for name, row in rows.items()
                 if name.startswith('candidate-' + stem + '.')}
        if not group:
            continue
        if len({b['emitted_sha256'] for row in group.values() for b in row['builds']}) != 1:
            raise RuntimeError(f'{stem}: mismatched Stage 3 input')
        for mode, row in group.items():
            for record in row['builds']:
                machine = record['machine']
                if record['input_sha256'] != row['raw']['sha256']:
                    raise RuntimeError(f'{stem}.{mode}: unstable input')
                if stem in workload.GROUPS and strict and mode in ('scalar', 'wide'):
                    if row['optimized']['helpers'] != workload.CLUSTER:
                        raise RuntimeError('missing cluster helpers')
                if strict and mode in ('scalar', 'wide', 'machine'):
                    if not machine['all_fde_covered']:
                        raise RuntimeError(f'{stem}.{mode}: missing FDE')
                    if stem != 'inverted':
                        hot = machine['hot']
                        if any(hot[k] != 0 for k in ('stack_bytes', 'spills', 'reloads', 'calls')):
                            raise RuntimeError(f'{stem}.{mode}: extra stack traffic or calls')
                if mode not in ('scalar', 'wide'):
                    continue
                expected = stem != 'inverted' and (mode == 'wide' or stem != 'pressure')
                if strict and len(machine['helpers']) != int(expected):
                    raise RuntimeError(f'{stem}.{mode}: expected {int(expected)} helpers')
                if row['allocation_checks'] != group['pgo']['allocation_checks']:
                    raise RuntimeError(f'{stem}.{mode}: changed heap traffic')
                if not expected and row['raw'] != group['pgo']['raw']:
                    raise RuntimeError(f'{stem}.{mode}: changed fallback')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fresh-client', action='store_true')
    parser.add_argument('--fixture', choices=(*workload.CASES, *workload.GROUPS), action='append')
    parser.add_argument('--mode', choices=profile.MODES, action='append')
    def configure(args):
        modes = set(args.mode or profile.MODES) | {'train', 'pgo'}
        args.case = [f'{stem}.{mode}' for stem in (args.fixture or workload.CASES)
                     for mode in profile.MODES if mode in modes]
        return builder(stack, args)

    with ExitStack() as stack:
        os.environ['LLVM_PROFILE_FILE'] = os.devnull
        benchmark(description=__doc__, name='cold', cases=(), parser=parser,
                  source=lambda case: workload.source(case.split('.')[0]),
                  metrics=metrics, verify=verify, driver=DATA / 'boolean-dispatch.c',
                  link_flags=('-Wl,--gc-sections',), count_env='BOOLEAN_COUNT',
                  validate=lambda case, n, outputs: workload.validate(case.split('.')[0], n, outputs),
                  builder_factory=configure)
