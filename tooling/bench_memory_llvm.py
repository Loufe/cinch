#!/usr/bin/env python3
"""CT-209. Exercise LLVM 20's actual MemProf collection, indexing and use.
Supply a bench_shape_sharing.py output directory containing candidate-heavy.
The original IR, object files and compiler are never modified.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
from tempfile import TemporaryDirectory

from bench_shape_sharing import validate


CONTROL = """#include <stdlib.h>
#include <stdio.h>
__attribute__((noinline)) int touch(int n) {
#ifdef __cplusplus
    volatile unsigned char *p = new unsigned char[128];
#else
    volatile unsigned char *p = malloc(128);
#endif
    p[0] = n;
    int v = p[0];
#ifdef __cplusplus
    delete[] p;
#else
    free((void*)p);
#endif
    return v;
}
int main(void) {
    int sum = 0;
    for (int i=0; i<1000; i++) sum += touch(i);
    printf("%d\\n", sum);
}
"""
FLAGS = ["-O2", "-fno-omit-frame-pointer", "-fno-optimize-sibling-calls",
         "-Wno-override-module"]
LINK = ["-Wl,--build-id", "-Wl,--gc-sections", "-no-pie"]


def run(*cmd, env=None, check=True):
    p = subprocess.run(cmd, text=True, capture_output=True, env=env, timeout=120)
    if check and p.returncode:
        raise RuntimeError(f"{cmd}: {p.stderr}")
    return p


def hints(ir):
    return {"allocation_attributes": re.findall(r'"memprof"="([^"]+)"', ir),
            "memprof_metadata": ir.count("!memprof "),
            "callsite_metadata": ir.count("!callsite ")}


def profile(tmp, binary, env, flags, source, tag, expect_debug=True):
    prefix = tmp / f"{tag}.raw"
    result = run(binary, env={**env, "MEMPROF_OPTIONS": f"log_path={prefix}"})
    raw, = tmp.glob(prefix.name + ".*")
    indexed = tmp / f"{tag}.profdata"
    exe = f"--profiled-binary={binary}"
    merged = run("llvm-profdata", "merge", exe, raw, "-o", indexed, check=False)
    if merged.returncode:
        if not expect_debug and "no entries in callstack map" in merged.stderr:
            return result, {"no_symbolized_stack": True}
        raise RuntimeError(merged.stderr)
    report = run("llvm-profdata", "show", "--memory", exe, raw).stdout
    # Inlined stacks repeat MemInfoBlock in each frame's record.
    # Report distinct observations, never sum the duplicates.
    blocks = sorted(set(re.findall(r"AllocCount:\s+(\d+)\s+TotalAccessCount:\s+(\d+).*?TotalSize:\s+(\d+)", report, re.S)))
    names = sorted(set(re.findall(r"SymbolName:\s+(\S+)", report, re.S)))
    replay = run(*flags, f"-fmemory-profile-use={indexed}", "-mllvm",
                 "-memprof-print-match-info", "-S", "-emit-llvm", source, "-o", "-")
    return result, {
        "raw_bytes": raw.stat().st_size, "indexed_bytes": indexed.stat().st_size,
        "stack_offsets": int(re.search(r"NumStackOffsets:\s+(\d+)", report)[1]),
        "symbols": names, "count_access_bytes": [[int(a), int(b), int(c)] for a, b, c in blocks],
        "use": hints(replay.stdout), "match_log": replay.stderr.strip(),
    }


def control(tmp, name, cpp, debug):
    src = tmp / (name + (".cpp" if cpp else ".c"))
    src.write_text(CONTROL)
    flags = ["clang++" if cpp else "clang", *FLAGS] + (["-g"] if debug else [])
    binary = tmp / name
    run(*flags, "-fmemory-profile", src, *LINK, "-o", binary)
    result, info = profile(tmp, binary, os.environ, flags, src, name, debug)
    if result.stdout.strip() != "124716":
        raise RuntimeError("control checksum mismatch")
    if debug and [1000, 2000, 128000] not in info["count_access_bytes"]:
        raise RuntimeError(f"{name} profile missing expected allocations: {info}")
    if cpp and debug and not info["use"]["allocation_attributes"]:
        raise RuntimeError("C++ allocation hint missing")
    return info


def measured(p):
    elapsed, checksum, _ = map(int, p.stdout.split())
    stats = dict((k, int(v)) for k, v in re.findall(r"([\w-]+)=(\d+)", p.stderr))
    if stats.get("leaked") != 0 or int(p.stdout.split()[2]) != 0:
        raise RuntimeError(p.stderr)
    return elapsed, checksum, stats["header-blocks"], stats["header-bytes"]


def experiment(tmp, src, objects, count, repeats, binaries):
    plain, instrumented = binaries
    env = dict(os.environ, CINCH_ALLOC_STATS="1", CINCH_RC_DEBUG="0", CINCH_LEAK_CHECK="1",
               BOOLEAN_COUNT=str(count))
    flags = ["clang", *FLAGS, "-g"]
    training, report = profile(tmp, instrumented, env, flags, src, str(count))
    _, checksum, blocks, size = measured(training)
    if not validate("heavy", count, list(map(int, training.stdout.split()[1:]))):
        raise RuntimeError(f"incorrect heavy checksum: {training.stdout}")
    if blocks != count or size != 16 * count:
        raise RuntimeError(f"expected one 16-byte header block per step: {training.stderr}")
    replay = tmp / "replay"
    run(*flags, f"-fmemory-profile-use={tmp / (str(count) + '.profdata')}",
        src, *objects, *LINK, "-o", replay)
    unrelated = tmp / "unrelated"
    if not unrelated.exists():
        run(*flags, f"-fmemory-profile-use={tmp / 'malloc.profdata'}",
            src, *objects, *LINK, "-o", unrelated)
    for binary in (plain, replay, unrelated):
        run("llvm-objcopy", "--dump-section", f".text={binary}.text", binary, tmp / "copy")
    text = replay.with_suffix(".text").read_bytes()
    report["same_plain_text"] = text == plain.with_suffix(".text").read_bytes()
    report["same_unrelated_text"] = text == unrelated.with_suffix(".text").read_bytes()
    modes = [plain, instrumented, replay]
    times = {b.name: [] for b in modes}
    for i in range(repeats):
        for binary in modes[i % 3:] + modes[:i % 3]:
            p = run(binary, env={**env, "MEMPROF_OPTIONS": f"log_path={tmp}/sample{i}"})
            elapsed, *observed = measured(p)
            if observed != [checksum, blocks, size]:
                raise RuntimeError(f"mismatch: {binary}: {observed}")
            times[binary.name].append(elapsed / count)
    return dict(count=count, checksum=checksum, header_blocks=blocks, header_bytes=size,
                ns_per_step=times, median_ns={k: median(v) for k, v in times.items()},
                profile=report)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stage", type=Path, default=Path("build/bootstrap/stage3"))
    parser.add_argument("--shape", type=Path, required=True)
    parser.add_argument("--counts", type=int, nargs="+", default=[10000, 100000, 1000000])
    parser.add_argument("--repeats", type=int, default=9)
    args = parser.parse_args()
    if args.repeats < 1 or min(args.counts) < 1 or len(set(args.counts)) != len(args.counts):
        parser.error("use positive repeats and distinct positive counts")
    cfg = json.loads((args.stage / "base-objects.json").read_text())
    src = args.shape / "candidate-heavy/bench.ll"
    objects = [args.shape / "candidate-provider/provider.o", args.shape / "driver.o",
               cfg["object"], cfg["runtime_archive"], "-ldl", "-lpthread", "-lm"]
    with TemporaryDirectory() as directory:
        tmp = Path(directory)
        report = {"compiler": run("clang", "--version").stdout.splitlines()[0],
                  "profdata": run("llvm-profdata", "--version").stdout.strip(),
                  "sha256": {Path(f).name: hashlib.sha256(Path(f).read_bytes()).hexdigest()
                             for f in [src, *objects[:4]]},
                  "malloc": control(tmp, "malloc", False, True),
                  "new": control(tmp, "new", True, True),
                  "new_no_debug": control(tmp, "new_no_debug", True, False)}
        flags = ["clang", *FLAGS, "-g"]
        ir = run(*flags, "-fmemory-profile", "-S", "-emit-llvm", src, "-o", "-").stdout
        report.update(debug_locations=ir.count("!dbg "),
                      shadow_loads=ir.count("load i64, ptr @__memprof_shadow_memory_dynamic_address"))
        binaries = [tmp / "plain", tmp / "instrumented"]
        for binary, extra in zip(binaries, [[], ["-fmemory-profile"]]):
            run(*flags, *extra, src, *objects, *LINK, "-o", binary)
        report["cinch"] = [experiment(tmp, src, objects, n, args.repeats, binaries)
                           for n in args.counts]
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
