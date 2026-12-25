"""Count dynamic tests and loads in the CT-211 worker, outside timing runs."""
import argparse
import json
import os
from pathlib import Path
import re
import tempfile

from callback_benchmark import CLANG, ROOT, digest, run
import discriminant_workload as corpus

KINDS = ('entries', 'loads', 'comparisons', 'branches', 'switches')
EVENTS = (r'entry:', r'  %.* = load ', r'  %.* = icmp ', r'  br i1 ', r'  switch ')
COUNTERS = '__cinch_match_counts'


def instrument(ir, worker):
    """Instrument only the tested function. Use a single-threaded client."""
    if COUNTERS in ir:
        raise ValueError('counter symbol collision')
    # Avoid retaining inferred read-only contracts on the instrumented code
    # or its callers. These are isolated untimed builds of verified test IR.
    ir = re.sub(r' memory\([^()]*\)', '', ir)
    lines = ir.splitlines()
    matches = [i for i, line in enumerate(lines) if line.startswith('define ')
               and re.search(r'@"?' + re.escape(worker) + r'"?\(', line)]
    start, = matches
    end = lines.index('}', start)
    ty = f'[{len(KINDS)} x i64]'
    for i in range(start + 1, end):
        for slot, regex in enumerate(EVENTS):
            if not re.match(regex, lines[i]):
                continue
            ptr = f'getelementptr ({ty}, ptr @{COUNTERS}, i64 0, i64 {slot})'
            counter = f'%{COUNTERS}{i}'
            code = (f'  {counter} = load volatile i64, ptr {ptr}, align 8\n'
                    f'  {counter}.inc = add i64 {counter}, 1\n'
                    f'  store volatile i64 {counter}.inc, ptr {ptr}, align 8')
            lines[i] = lines[i] + '\n' + code if slot == 0 else code + '\n' + lines[i]
            break
    return '\n'.join(lines + [f'@{COUNTERS} = global {ty} zeroinitializer, align 8', ''])


def measure(root, stage):
    cfg = json.loads((stage / 'base-objects.json').read_text())
    rows = json.loads((root / 'report.json').read_text())['results']
    results = {}
    with tempfile.TemporaryDirectory() as tmp:
        scratch = Path(tmp)
        writer = f'''#include <inttypes.h>
#include <stdio.h>
extern uint64_t {COUNTERS}[];
__attribute__((destructor)) static void save(void) {{
    fprintf(stderr, "tests");
    for (unsigned i = 0; i < {len(KINDS)}; ++i)
        fprintf(stderr, " %" PRIu64, {COUNTERS}[i]);
    fprintf(stderr, "\\n");
}}
'''
        (scratch / 'counts.c').write_text(writer)
        run(scratch, CLANG, '-O2', '-c', 'counts.c')
        for label, row in rows.items():
            side, case = label.split('-', 1)
            source = root / label / 'optimized.ll'
            obj = root / f'{side}-provider/provider.o'
            if (digest(source) != row['optimized']['sha256']
                    or digest(obj) != row['builds'][-1]['provider_object_sha256']
                    or digest(stage / 'base-objects.json') != row['objects_sha256']):
                raise RuntimeError(f'{label}: stale build')
            ir = instrument(source.read_text(), row['optimized']['worker'])
            (scratch / 'measure.ll').write_text(ir)
            run(scratch, 'opt', '-passes=verify', '-disable-output', 'measure.ll')
            run(scratch, CLANG, '-O2', '-Xclang', '-disable-llvm-passes', '-c', 'measure.ll')
            run(scratch, CLANG, 'measure.o', 'counts.o', obj, root / 'driver.o', cfg['object'],
                cfg['runtime_archive'], '-ldl', '-lpthread', '-lm', '-Wl,--gc-sections', '-o', 'bench')
            results[label] = []
            for n, stop in ((257, 3), (257, 65), (65_536, 0)):
                env = dict(os.environ, CINCH_LEAK_CHECK='1', DISCRIMINANT_STOP=str(stop),
                           BOOLEAN_COUNT=str(n))
                proc = run(scratch, './bench', env=env)
                counts = list(map(int, re.search(r'^tests ([0-9 ]+)$', proc.stderr, re.M)[1].split()))
                if ('leaked=0' not in proc.stderr or counts[0] != (stop or n)
                        or not corpus.validate(case, n, list(map(int, proc.stdout.split()))[1:], stop)):
                    raise RuntimeError(f'{label}: wrong result or entry count {counts}')
                results[label].append(dict(count=n, stop=stop, **dict(zip(KINDS, counts, strict=True))))
            print(label, results[label][-1], flush=True)
    (root / 'operations.json').write_text(json.dumps(results, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stage', type=Path, default=ROOT / 'build/bootstrap/stage3')
    parser.add_argument('--work', type=Path, default=ROOT / 'build/discriminant')
    args = parser.parse_args()
    measure(args.work.resolve(), args.stage.resolve())
