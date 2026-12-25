"""Interleaved Stage 3 compile timings with a byte-for-byte release IR oracle."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import random
import statistics
import tempfile
import time

from bench_shape_sharing import server, send
from callback_benchmark import ROOT, digest


def measure(stage, out, samples, cases, seed, candidate=None):
    servers = {}
    report = dict(seed=seed, results={})
    rng = random.Random(seed)
    binaries = {'stage3': stage / 'cinch'}
    if candidate:
        out.mkdir(exist_ok=True, parents=True)
        binaries['candidate'] = candidate
    elif samples:
        pair = json.loads((out / 'pair.json').read_text())
        for mode, record in pair['binaries'].items():
            if digest(out / mode) != record['sha256']:
                raise ValueError(f'wrong binary {mode}')
            binaries[mode] = out / mode
    report['compiler_sha256'] = {k: digest(v) for k, v in binaries.items()}
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
        work = Path(tmp)
        for mode, binary in binaries.items():
            servers[mode] = server(stack, work, stage, binary)
        # Linux process CPU clock via clock_getcpuclockid(3). A pthread
        # clock would miss other threads of the Stage 3 worker process.
        from ctypes import CDLL, byref, c_int
        libc = CDLL(None)
        clocks = {}
        for mode, proc in servers.items():
            clock = c_int()
            if libc.clock_getcpuclockid(proc.pid, byref(clock)):
                raise RuntimeError(f'no CPU clock for {mode}')
            clocks[mode] = clock.value
        for case in cases:
            source = ROOT / 'seed/tests/cinch' / f'{case}.cinch'
            dest = work / 'unit.ll'
            row = dict(source_sha256=digest(source), samples_ns={k: [] for k in binaries},
                       cpu_ns={k: [] for k in binaries})
            report['results'][case] = row
            for i in range(-1, samples):
                for mode in rng.sample(list(servers), len(servers)):
                    cpu_start = time.clock_gettime_ns(clocks[mode])
                    start = time.perf_counter_ns()
                    send(servers[mode], 'Main', source, dest, [], client='release-ir')
                    elapsed = time.perf_counter_ns() - start
                    cpu = time.clock_gettime_ns(clocks[mode]) - cpu_start
                    actual = digest(dest)
                    # Explicit candidate mode permits codegen changes between
                    # compilers but still requires determinism on every run.
                    hashes = row.setdefault('compiler_ir_sha256', {}) if candidate else row
                    if actual != hashes.setdefault(mode if candidate else 'ir_sha256', actual):
                        raise RuntimeError(f'{mode} {case}: different IR')
                    dest.unlink()
                    if i >= 0:
                        row['samples_ns'][mode].append(elapsed)
                        row['cpu_ns'][mode].append(cpu)
            if samples:
                row['median_ms'] = {k: statistics.median(v) / 1e6 for k, v in row['samples_ns'].items()}
                row['median_cpu_ms'] = {k: statistics.median(v) / 1e6 for k, v in row['cpu_ns'].items()}
                print(case, row['median_ms'], row['median_cpu_ms'], flush=True)
            else:
                print(case, row['compiler_ir_sha256'] if candidate else row['ir_sha256'], flush=True)
    if samples:
        (out / f'samples-{seed}.json').write_text(json.dumps(report, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stage', type=Path, default=ROOT / 'build/bootstrap/stage3')
    parser.add_argument('--out', type=Path, default=ROOT / 'build/cold-pair')
    parser.add_argument('--candidate', type=Path,
                        help='compare a compiler with possibly different IR against the stage')
    parser.add_argument('--samples', type=int, default=9, help='0 to preflight without timing')
    parser.add_argument('--seed', type=int, default=210)
    parser.add_argument('--cases', nargs='+', default=[
        'fold_loops/simulation', 'perceus_coalesce_moves/moves_and_coalesce',
        'simd_lex/simd_text_lex_edge_cases', 'string_fast/boundaries',
        'cross_call_effects/continuation_machine'])
    args = parser.parse_args()
    measure(args.stage.resolve(), args.out.resolve(), args.samples, args.cases, args.seed,
            args.candidate.resolve() if args.candidate else None)
