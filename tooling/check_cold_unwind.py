"""Re-link existing CT-210 client objects and unwind from inside the slow path."""
import argparse
import json
import os
from pathlib import Path
import re
import tempfile

from callback_benchmark import CLANG, DATA, ROOT, run
import cold_workload as workload
from cold_machine import _symbols


def probe(root, stage):
    cfg = json.loads((stage / 'base-objects.json').read_text())
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        run(work, CLANG, '-O2', '-c', DATA / 'cold-unwind.c', '-o', 'hook.o')
        for case in workload.CASES:
            modes = ['stock', 'scalar']
            if (root / f'candidate-{case}.machine/bench.o').exists():
                modes.append('machine')
            if case == 'pressure' and (root / 'candidate-pressure.wide/bench.o').exists():
                modes.append('wide')
            for mode in modes:
                obj = root / f'candidate-{case}.{mode}' / 'bench.o'
                run(work, CLANG, '-no-pie', obj, root / 'candidate-provider/provider.o',
                    root / 'driver.o', 'hook.o', cfg['object'], cfg['runtime_archive'],
                    '-ldl', '-lpthread', '-lm', '-Wl,--gc-sections,--wrap=fixture/provider.mix',
                    '-o', 'bench')
                symbols = _symbols(work, 'bench')
                result = run(work, './bench', env=dict(os.environ, CINCH_LEAK_CHECK='1',
                             CINCH_RC_DEBUG='1', BOOLEAN_COUNT='257'))
                if 'leaked=0' not in result.stderr or not workload.validate(
                        case, 257, list(map(int, result.stdout.split()))[1:]):
                    raise RuntimeError(f'{case}.{mode}: incorrect replay')
                pcs = [int(x, 16) - 1 for x in re.findall(r'cold-pc=([0-9a-f]+)', result.stderr)]
                trace = [s for pc in pcs for s, (a, n) in symbols.items() if a <= pc < a + n]
                worker = 'cinch.typed.m.Main.' + ('advance' if case == 'renamed' else 'step')
                if mode == 'machine' and case != 'inverted':
                    worker += '.cold'
                elif mode in ('scalar', 'wide') and case != 'inverted' and (case != 'pressure' or mode == 'wide'):
                    worker += '.cold.1'
                print(case, mode, trace)
                if worker not in trace or 'cinch.typed.exit' not in trace[trace.index(worker)+1:]:
                    raise RuntimeError(f'{case}.{mode}: failed to unwind through {worker}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--work', type=Path, default=ROOT / 'build/cold')
    parser.add_argument('--stage', type=Path, default=ROOT / 'build/bootstrap/stage3')
    args = parser.parse_args()
    probe(args.work.resolve(), args.stage.resolve())
