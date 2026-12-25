"""Re-link two experimental Linux Stage 3 compilers on matched O2 inputs."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import resource
import subprocess
import tempfile
import time

from callback_benchmark import CLANG, ROOT, digest, run

MODES = ('control', 'late')


def compile_pair(item):
    index, name, path, tmp = item
    times = {}
    obj = {}
    for mode in MODES[::(-1 if index % 2 else 1)]:
        pipeline = 'default<O2>' + (',hotcoldsplit' if mode == 'late' else '')
        start = time.perf_counter_ns()
        bc = subprocess.check_output(['opt', f'-passes={pipeline}', path, '-o', '-'], timeout=180)
        obj[mode] = tmp / f'{index}.{mode}.o'
        subprocess.run([CLANG, '-O2', '-Wno-override-module', '-ffunction-sections',
                        '-fdata-sections', '-Xclang', '-disable-llvm-passes', '-x', 'ir',
                        '-c', '-', '-o', obj[mode]], input=bc, check=True, timeout=180)
        times[mode] = time.perf_counter_ns() - start
    return name, obj, times


def build(stage, audit, out, jobs):
    out.mkdir(exist_ok=True, parents=True)
    metadata = stage / 'modules.json'
    modules = json.loads(metadata.read_text())['modules']
    link = json.loads((stage / 'link-objects.json').read_text())
    base = json.loads((stage / 'base-objects.json').read_text())
    if (digest(metadata) != audit['manifest_sha256'] or set(modules) != set(audit['o2'])
            or run(out, 'opt', '--version').stdout.splitlines()[0] != audit['llvm']):
        raise ValueError('Run audit_cold.py --all-o2 for this toolchain and stage first')
    report = dict(llvm=audit['llvm'], manifest_sha256=digest(metadata), times_ns={}, binaries={})
    with tempfile.TemporaryDirectory(dir=out) as temp:
        items = []
        for name, result in audit['o2'].items():
            if result['extracted'] or result['newly_cold']:
                directory = name.replace('/', '__')
                path = stage / 'modules' / directory / 'unit.ll'
                if digest(path) != modules[name]['ir_sha256']:
                    raise ValueError(f'stale input {name}')
                items.append((len(items), directory, path, Path(temp)))
        replacements = {}
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            for name, obj, times in pool.map(compile_pair, items):
                replacements[name] = obj
                report['times_ns'][name] = times
        for mode in MODES:
            objects = []
            seen = set()
            for item in link['objects']:
                directory = Path(item).parts[1]
                if directory not in replacements:
                    objects.append(stage / item)
                elif directory not in seen:
                    # An entire module replaces all of its original shards.
                    objects.append(replacements[directory][mode])
                    seen.add(directory)
            if seen != replacements.keys():
                raise RuntimeError('unlinked replacement')
            run(out, CLANG, '-O2', '-Wl,--gc-sections', *objects, base['object'],
                base['runtime_archive'], '-ldl', '-lpthread', '-lm', '-o', mode)
            binary = out / mode
            run(out, binary, '--help')
            section = run(out, 'llvm-size', '-A', mode).stdout
            report['binaries'][mode] = dict(sha256=digest(binary), bytes=binary.stat().st_size,
                text=sum(int(line.split()[1]) for line in section.splitlines() if line.startswith('.text')))
    (out / 'pair.json').write_text(json.dumps(report, indent=2))
    print(len(items), 'paired modules', report['binaries'])


if __name__ == '__main__':
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('audit', type=Path)
    parser.add_argument('--stage', type=Path, default=ROOT / 'build/bootstrap/stage3')
    parser.add_argument('--out', type=Path, default=ROOT / 'build/cold-pair')
    parser.add_argument('--jobs', type=int, default=2)
    args = parser.parse_args()
    build(args.stage.resolve(), json.loads(args.audit.read_text()), args.out.resolve(), args.jobs)
