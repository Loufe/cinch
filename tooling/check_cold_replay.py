"""CT-210. Exercise LLVM feedback replay after a source-removed provider edit."""
import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import shutil
import sys
import tempfile

from callback_benchmark import CLANG, DATA, ROOT, run
import cold_profile as profile
import cold_workload as workload


def alternate_provider():
    # Keep the exported ABI and arithmetic, but make the multiply a separate
    # call so LLVM cannot canonicalize the new object back to the original.
    source = workload.provider_source()
    return source.replace("wrapping-mul-i64 x 33", "scale x") + """
#[noinline]
scale: I64 -> I64
scale x = wrapping-mul-i64 x 33
"""


def check_rejection(client, training, key, reason):
    original = (client / "bench.ll").read_bytes()
    if profile.replay(training, key) is not None:
        raise RuntimeError(f"{reason}: accepted stale feedback")
    for mode in ("pgo", "guided", "tuned", "scalar", "wide", "machine"):
        flags = profile.apply(client, mode, training, key)
        if flags or (client / "bench.ll").read_bytes() != original:
            raise RuntimeError(f"{reason}: {mode} changed the stock pipeline")


def replay(root, stage):
    training = root / "candidate-shared.train"
    stock = root / "candidate-shared.stock"
    provider = root / "candidate-provider"
    versions = [run(DATA, tool, "--version").stdout.splitlines()[0]
                for tool in (CLANG, "opt", "llvm-profdata")]
    original = profile.identity(stock, provider, versions)
    if profile.replay(training, original) is None:
        raise RuntimeError("expected the original profile to match the stock build")

    with tempfile.TemporaryDirectory(prefix="cold-replay-") as directory, ExitStack() as stack:
        scratch = Path(directory).resolve()
        shutil.copyfile(root / "driver.o", scratch / "driver.o")
        # Run the matching profile through the actual LLVM pipeline on a copy.
        # Neither the stock IR nor the benchmark's training artifacts are mutable.
        shutil.copyfile(stock / "bench.ll", scratch / "bench.ll")
        if profile.apply(scratch, "guided", training, original) != profile.SPLIT:
            raise RuntimeError("valid feedback did not enable guided splitting")
        if (scratch / "bench.ll").read_bytes() == (stock / "bench.ll").read_bytes():
            raise RuntimeError("valid feedback left stock IR unchanged")

        client = scratch / "replacement-shared"
        client.mkdir()
        shutil.copyfile(stock / "Main.cinch", client / "Main.cinch")
        replacement = scratch / "replacement-provider"

        def verify(work, case):
            key = profile.identity(work, replacement, versions)
            if key["module"] != original["module"] or key["driver"] != original["driver"]:
                raise RuntimeError("provider edit changed the client or driver")
            # Exercise each dependency independently using real artifact bytes,
            # without actually linking a mismatched object/interface pair.
            for field in ("layer", "provider"):
                if key[field] == original[field]:
                    raise RuntimeError(f"provider edit did not change {field}")
                check_rejection(work, training, {**original, field: key[field]}, field)
            check_rejection(work, training, key, "rebuilt provider")
            return ()

        build = workload.layered_builder(stack, True, alternate_provider, verify)
        flags = ("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ()
        build(client, stage, stage / "cinch", flags, case="shared")
        env = dict(os.environ, CINCH_RC_DEBUG="1", CINCH_LEAK_CHECK="1", CINCH_ALLOC_STATS="1")
        for count in (0, 1, 63, 64, 65, 127, 128, 129, 65536):
            result = run(client, "./bench", env=dict(env, BOOLEAN_COUNT=str(count)))
            values = list(map(int, result.stdout.split()))
            if "leaked=0" not in result.stderr or not workload.validate("shared", count, values[1:]):
                raise RuntimeError(f"incorrect fallback at {count}: {result.stdout}\n{result.stderr}")
    print("Unchanged client rejected stale layer and object feedback. RC boundary checks passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, default=ROOT / "build/cold")
    parser.add_argument("--stage", type=Path, default=ROOT / "build/bootstrap/stage3")
    args = parser.parse_args()
    replay(args.work.resolve(), args.stage.resolve())
