"""Guard LLVM IR feedback with exact client, dependency and tool identities."""
import json
import os
from pathlib import Path
import tempfile

from callback_benchmark import digest, run

TRAIN = 65_536
GENERATE = '-fprofile-generate'
SPLIT = ('-mllvm', '-hot-cold-split')
SECTION = ('-mllvm', '-enable-cold-section')
TUNED = ('-mllvm', '-hotcoldsplit-cold-probability-denom=32',
         '-mllvm', '-hotcoldsplit-max-params=6')
MODES = ('train', 'stock', 'split', 'pgo', 'guided', 'tuned', 'scalar', 'wide', 'machine')


def identity(work, provider, toolchain):
    return dict(toolchain=toolchain, module=digest(work / 'bench.ll'),
                layer=digest(provider / 'layer.cpk'), provider=digest(provider / 'provider.o'),
                driver=digest(work.parent / 'driver.o'))


def train(work, key, validate):
    """Check execution before publishing a profile. Publish its binding last."""
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        raw = Path(tmp) / 'train.profraw'
        env = dict(os.environ, CINCH_LEAK_CHECK='1', BOOLEAN_COUNT=str(TRAIN),
                   LLVM_PROFILE_FILE=str(raw))
        result = run(work, './bench', env=env)
        if 'leaked=0' not in result.stderr or not validate(TRAIN, list(map(int, result.stdout.split()))[1:]):
            raise RuntimeError(f'{work}: incorrect training result')
        profile = Path(tmp) / 'train.profdata'
        run(work, 'llvm-profdata', 'merge', raw, '-o', profile)
        record = dict(inputs=key, sha256=digest(profile))
        stamp = Path(tmp) / 'identity.json'
        stamp.write_text(json.dumps(record, sort_keys=True))
        profile.replace(work / profile.name)
        stamp.replace(work / stamp.name)
        return record


def replay(folder, key):
    profile = folder / 'train.profdata'
    try:
        # Corrupt, partial or stale data cannot select a pipeline.
        stamp = folder / 'identity.json'
        if stamp.stat().st_size > 8192:
            return None
        record = json.loads(stamp.read_bytes())
        if record == dict(inputs=key, sha256=digest(profile)):
            return profile
    except (OSError, ValueError, RecursionError):
        pass
    return None


def apply(work, mode, folder, key):
    from cold_outline import outline
    src = work / 'bench.ll'
    if mode == 'stock':
        return ()
    if mode == 'split':
        return SPLIT
    if mode not in MODES:
        raise ValueError(mode)
    if mode == 'train':
        pipeline = ['-passes=pgo-instr-gen,instrprof']
    else:
        profile = replay(folder, key)
        if profile is None:
            return ()
        pipeline = ['-passes=pgo-instr-use', f'-pgo-test-profile-file={profile}']
    result = run(work, 'opt', *pipeline, '-S', 'bench.ll', '-o', '-')
    if result.stderr:
        raise RuntimeError(result.stderr)
    ir = result.stdout
    if mode in ('scalar', 'wide'):
        ir = outline(ir, limit=6 if mode == 'scalar' else 16)
    src.write_text(ir)
    if mode == 'machine':
        # The calibrated training length is fixed. Keep blocks executed at
        # least 1/32 of that count. This threshold is global to the module.
        return ('-fsplit-machine-functions', '-mllvm', '-mfs-psi-cutoff=0',
                '-mllvm', f'-mfs-count-threshold={TRAIN // 32}')
    if mode == 'guided':
        return SPLIT
    if mode == 'tuned':
        return SPLIT + TUNED + SECTION
    return ()
