"""Generate ordered nested matrices and compare Stage 3 with a row interpreter."""
import argparse
from contextlib import ExitStack
from dataclasses import dataclass
import json
import os
from pathlib import Path
import random
import re
import tempfile

from callback_benchmark import CLANG, DATA, ROOT, digest, run
import discriminant_workload as corpus

# Each shape mask is an independent denotation of its source pattern.
SHAPES = {1: '(Wrap (Inner True))', 2: '(Wrap (Inner False))', 3: '(Wrap (Inner _))',
          4: '(Wrap Blind)', 7: '(Wrap _)', 8: 'Vacant', 15: '_'}


@dataclass(frozen=True)
class Row:
    shapes: int
    key: int | None
    mask: int
    bits: int

    def accepts(self, shape, key, n):
        return (self.shapes & (1 << shape) and self.key in (None, key)
                and (n & self.mask) == self.bits)


def generate(rng, index):
    # Alternate dense, highly colliding, and wildcard-heavy columns.
    count = (4, 8, 12)[index % 3]
    rows = []
    for k in range(count):
        shape = rng.choice([1, 2, 3, 4, 7, 8])
        key = k if index % 4 != 1 else k % 3
        rows.append(Row(shape, key, 16, 0))
        if rng.randrange(2):
            rows.append(Row(shape, key, 32, 0))
        if rng.randrange(3) == 0:
            rows.append(Row(15, key, 48, 48))
        if index % 4 == 2 or rng.randrange(6) == 0:
            rows.append(Row(rng.choice([1, 3, 7, 8]), None, 64, rng.choice([0, 64])))
    rows.append(Row(15, None, 0, 0))
    return rows


def program(matrices):
    declarations, calls = [], []
    for index, rows in enumerate(matrices):
        name = f'probe{index}'
        reverse = index % 2
        sig = 'I64 -> Mark' if reverse else 'Mark -> I64'
        declarations.extend(['#[noinline]', f'{name}: {sig} -> I64 -> I64'])
        for result, row in enumerate(rows):
            flag = SHAPES[row.shapes]
            key = '_' if row.key is None else str(row.key)
            pats = f'{key} {flag}' if reverse else f'{flag} {key}'
            guard = f'n | eq-i64 (bit-and-i64 n {row.mask}) {row.bits}' if row.mask else '_'
            declarations.append(f'{name} {pats} {guard} = {result}')
        calls.append(f'{name} ' + ('key flag n' if reverse else 'flag key n'))
    value = '0'
    for call in calls:
        value = f'(wrapping-add-i64 (wrapping-mul-i64 {value} 33) ({call}))'
    source = corpus.source('sparse')
    a = source.index('#[noinline]\nchoose:')
    b = source.index('update:', a)
    return (source[:a] + '\n'.join(declarations) + '\n\n' + source[b:]).replace(
        'bit-and-i64 n 127', 'bit-and-i64 n 15').replace('(choose flag key n)', value)


def checksum(matrices, count, stop):
    total = 0
    for n in range(count, count - (stop or count), -1):
        value = 0
        for rows in matrices:
            match = next(i for i, row in enumerate(rows) if row.accepts((n >> 7) & 3, n & 15, n))
            value = (value * 33 + match) & corpus.MASK
        total = (total * 33 + value) & corpus.MASK
    return total


def check(stage, compiler, batches, seed):
    rng = random.Random(seed)
    records = []
    with tempfile.TemporaryDirectory() as temp, ExitStack() as stack:
        root = Path(temp)
        work = root / 'candidate-generated'
        work.mkdir()
        run(root, CLANG, '-O2', '-c', corpus.DRIVER, '-o', 'driver.o')
        build = corpus.builder(stack)
        for batch in range(batches):
            matrices = [generate(rng, i) for i in range(12)]
            text = program(matrices)
            (work / 'Main.cinch').write_text(text)
            build(work, stage, compiler, ('-Wl,--gc-sections',), case='generated')
            ir = (work / 'bench.ll').read_text()
            names = re.findall(r'^define [^\n]*?@"cinch\.typed\.m\.Main\.(probe\d+)(?:#b)?"\(', ir, re.M)
            if set(names) != {f'probe{i}' for i in range(len(matrices))}:
                raise RuntimeError(f'missing generated worker in batch {batch}')
            results = []
            for n, stop in ((512, 0), (513, 1), (1025, 65), (4097, 0)):
                env = dict(os.environ, CINCH_LEAK_CHECK='1', CINCH_RC_DEBUG='1',
                           BOOLEAN_COUNT=str(n), DISCRIMINANT_STOP=str(stop))
                proc = run(work, './bench', env=env)
                expected = [checksum(matrices, n, stop), stop or n]
                if list(map(int, proc.stdout.split()))[1:] != expected or 'leaked=0' not in proc.stderr:
                    raise RuntimeError(f'batch {batch}, seed {seed}: {proc.stdout}, expected {expected}')
                results.append(expected)
            records.append(dict(source=digest(work / 'Main.cinch'), ir=digest(work / 'bench.ll'),
                                rows=sum(map(len, matrices)), results=results))
    print(json.dumps(dict(seed=seed, compiler=digest(compiler), batches=records), indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stage', type=Path, default=ROOT / 'build/bootstrap/stage3')
    parser.add_argument('--compiler', type=Path)
    parser.add_argument('--batches', type=int, default=8)
    parser.add_argument('--seed', type=int, default=211)
    args = parser.parse_args()
    check(args.stage.resolve(), (args.compiler or args.stage / 'cinch').resolve(), args.batches, args.seed)
