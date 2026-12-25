"""Measure coverage of CT-209 proofs over existing Stage 3 compiler modules."""
import argparse
from collections import Counter
import json
from pathlib import Path

from callback_benchmark import ROOT, digest
import memory_context as mc


def audit(modules):
    stats = Counter()
    candidates = []
    manifest = json.loads((modules.parent / 'modules.json').read_text())['modules']
    for name, record in sorted(manifest.items()):
        path = modules / name.replace('/', '__') / 'unit.ll'
        if digest(path) != record['ir_sha256']:
            raise ValueError(f'Stale module {path}')
        ir = path.read_text()
        stats['modules'] += 1
        stats['constructor_calls'] += ir.count('call ptr @cinch.typed.alloc.ctor')
        # Include export wrappers in the census even though the profiler
        # only rewrites ordinary typed callers.
        lines = ir.splitlines()
        factories = {symbol for symbol, args, start, end in mc.functions(lines)
                     if mc.factory(symbol, args, lines[start:end])}
        stats['factories'] += len(factories)
        for i, line in enumerate(lines):
            call = mc.CALL.fullmatch(line)
            if call and call[2] in factories:
                stats['all_direct_calls'] += 1
                stats['returned_immediately'] += lines[i + 1] == f'  ret i64 {call[1]}'
        sites = mc.analyze(ir)
        stats['profileable_sites'] += len(sites)
        stats['local_sites'] += sum(site.local for site in sites)
        if any(site.local for site in sites):
            result = mc.specialize(ir, static=True)
            if result != ir:
                candidates.append(path.parent.name)
                stats['workers'] += result.count('define internal i64 @__cinch_memory_worker_')
                stats['workers'] += result.count('define internal { i64, i64 } @__cinch_memory_worker_')
    if not stats['modules']:
        raise ValueError(f'No compiler modules under {modules}')
    return dict(stats=stats, candidates=candidates)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('modules', type=Path, nargs='?', default=ROOT / 'build/bootstrap/stage3/modules')
    print(json.dumps(audit(parser.parse_args().modules), indent=2))
