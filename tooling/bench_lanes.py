#!/usr/bin/env python3
"""CT-213. Time affine uint32 lanes, excluding allocation and verification.

Example with both compiler and LLVM controls (use separate output directories)

    python3 tooling/bench_lanes.py --baseline-compiler old/cinch --counts 63 1024 1000003
    python3 tooling/bench_lanes.py --compare vectorizers --work build/lane-llvm

Each timed element contributes one result. All builds also run short, unaligned,
aliased and truncated cases. Use --guard for a separate replay of the optimized client
checking the byte ranges and traffic of its unaligned payload accesses.
"""
import argparse
from contextlib import ExitStack
from functools import partial
import json
import os
import re
import sys
import tempfile
from pathlib import Path

import lane_workload as corpus
from callback_benchmark import CLANG, DATA, benchmark, run, sample, shape

DRIVER = DATA / "lane-driver.c"
COUNT = "LANE_COUNT"
MASK = 2**32 - 1
DISABLED = ("-fno-vectorize", "-fno-slp-vectorize")
PAIRS = {"vectorizers": {"baseline": {"clang_flags": DISABLED}, "candidate": {}}}


def validate(case, count, outputs, *, alias=0, stop=0):
    # Closed-form sum independent of the C driver's per-word comparison.
    n = min(count, stop) if stop else count
    triangular = n * (n - 1) // 2
    if alias == 3:
        previous, total = count, 0
        for i in range(n):
            previous = (previous * 3 + 19 * i - 2) & MASK
            total += previous
    elif alias == 1:
        total = 4 * (n * count - 37 * triangular)
    else:
        total = n * (3 * count - 2) - 92 * triangular
    visits = n + int(n < count) if case == "opaque" else 0
    return outputs == [n, total & MASK, visits]


def metrics(ir):
    # Keep the location of each pack. Integer arithmetic in a helper is
    # weaker evidence than directly loading and storing a pack in the loop.
    workers = {}
    for name, body in re.findall(r'^define [^\n]*?@"?([^"(]+)"?\([^\n]*\{\n(.*?)^\}', ir, re.S | re.M):
        widths = re.findall(r'\b(?:add|mul|shl|sub) (?:n[su]w )*<(\d+) x i32>', body)
        calls = re.findall(r'\bcall i128 @"?prim/wide\.simd-u32x4-(mul|add)"?\(', body)
        # load-u128-at and store-u128-at can lower to byte vectors and
        # whole i128 accesses. Both move one pack without shuffling.
        memory = re.findall(
            r'\b(load|store) (?:<(\d+) x i(\d+)>|i(\d+))[^\n]*?, ptr [^,]+, align 1\b', body)
        wide = [op for op, lanes, bits, size in memory
                if int(lanes or 1) * int(bits or size) >= 128]
        if not widths and not calls and not memory:
            continue
        workers[name] = dict(widths=sorted(set(map(int, widths))),
                             loads=wide.count("load"), stores=wide.count("store"),
                             arithmetic=len(widths), imported_simd=calls,
                             scalar_memory=len(memory) - len(wide))
    return dict(packed_arithmetic=sum(w["arithmetic"] for w in workers.values()),
                imported_simd_calls=sum(len(w["imported_simd"]) for w in workers.values()),
                packed_loads=sum(w["loads"] for w in workers.values()),
                packed_stores=sum(w["stores"] for w in workers.values()), lane_workers=workers)


def machine_metrics(assembly):
    return dict(packed_ops=len(re.findall(
        r'\b(?:v?p(?:addd|subd|mulld|slld)|(?:add|sub|mul|shl)\s+v\d+\.[24]s)\b', assembly)))


def boundaries():
    # Test every remainder, including a stop in the middle of a pack.
    for alias in range(4):
        for n in (0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 33, 257):
            yield n, alias, (n + alias) % 16, 0
        for stop in (1, 2, 3, 4, 5, 8, 9, 16, 17, 18):
            yield 17, alias, (stop + alias) % 16, stop


def exercise(work, case, guarded=False):
    for n, alias, offset, stop in boundaries():
        env = dict(LANE_ALIAS=str(alias), LANE_OFFSET=str(offset), LANE_STOP=str(stop))
        try:
            sample(work, n, case, True, COUNT, partial(validate, alias=alias, stop=stop),
                   extra_env=env)
        except RuntimeError as err:
            raise RuntimeError(f"{case} {n=} {alias=} {offset=} {stop=} {guarded=}") from err


def guard(work, case, stage, flags):
    # Instrument after optimization so the replay sees widened accesses.
    cfg = json.loads((stage / "base-objects.json").read_text())
    provider = work.parent / (work.name.split("-", 1)[0] + "-provider") / "provider.o"
    libs = ["-ldl", "-lpthread", "-lm"] if sys.platform.startswith("linux") else []
    ir = (work / "optimized.ll").read_text()
    # Bytes operations use align 1. Check each scalar or vector load/store
    # directly, without poisoning adjacent RC headers in the same slab.
    access = re.compile(
        r"^  (?:%[-.$\w]+ = )?(load|store) (?:<(\d+) x )?i(8|16|32|64|128)>?"
        r"[^\n]*?, ptr (%[-.$\w]+), align 1\b", re.M)

    def instrument(match):
        operation, lanes, bits, ptr = match.groups()
        size = int(lanes or 1) * int(bits) // 8
        return (f"  call void @lane_guard(ptr {ptr}, i64 {size}, i32 {int(operation == 'store')})\n"
                + match[0])

    annotated, sites = access.subn(instrument, ir)
    if not sites:
        raise RuntimeError("no client payload accesses to check")
    with tempfile.TemporaryDirectory(dir=work) as directory:
        replay = Path(directory)
        (replay / "guard.ll").write_text(annotated + "\ndeclare void @lane_guard(ptr, i64, i32)\n")
        run(replay, CLANG, "-DLANE_GUARD", "guard.ll", DRIVER, provider,
            cfg["object"], cfg["runtime_archive"], *libs, *flags, "-o", "bench")
        exercise(replay, case, True)


def verify(results, require_fold):
    for key, row in results.items():
        side, case = key.split("-", 1)
        if any(b["emitted_sha256"] != row["raw"]["sha256"] for b in row["builds"]):
            raise RuntimeError(f"{key}: repeated emission changed IR")
        baseline = results.get("baseline-" + case)
        if side == "candidate" and baseline:
            if row["builds"][0]["provider_source_sha256"] != baseline["builds"][0]["provider_source_sha256"]:
                raise RuntimeError(f"{key}: different provider source")
        workers = row["without_vectorizers"]["lane_workers"]
        if case == "interleaved":
            # A shifted alias is a recurrence. Demand the ordered worker
            # on both compilers, independently of any positive fold gate.
            scalar = [w for name, w in workers.items() if ".Main.kernel" in name]
            if not any(w["scalar_memory"] >= 12 and not (w["arithmetic"] or w["loads"]
                       or w["stores"] or w["imported_simd"]) for w in scalar):
                raise RuntimeError(f"{key}: missing four interleaved scalar load/load/store groups")
        if not require_fold or side != "candidate":
            continue
        # Only the three buffers are allocated, including for empty input.
        # A boxed vector per iteration would grow this count with the extent.
        for n, counters in row["allocation_checks"].items():
            if "header-blocks=3" not in counters.split():
                raise RuntimeError(f"{key}: expected three buffer headers at {n}, saw {counters}")
        for name, worker in workers.items():
            if ".Main.tail" in name or ".Main.observed" in name:
                if worker["arithmetic"] or worker["loads"] or worker["stores"]:
                    raise RuntimeError(f"{key}: widened the scalar or effectful path in {name}")
        if case in ("adjacent", "renamed", "manual", "local", "permuted-loads", "permuted-stores", "separate"):
            kernel = "transform" if case == "renamed" else "kernel"
            kernel_workers = [w for name, w in workers.items() if f".Main.{kernel}" in name]
            if case == "manual" and any(w["imported_simd"] == ["mul", "add"] for w in kernel_workers):
                continue
            if not any(4 in w["widths"] for w in kernel_workers):
                raise RuntimeError(f"{key}: no packed i32 arithmetic in {kernel} with LLVM vectorizers disabled")
            # LLVM's own SLP can reassemble a permutation. Inspect the
            # no-vectorizer worker to isolate the compiler's access plan.
            if case in ("adjacent", "renamed", "permuted-loads", "permuted-stores", "separate"):
                expected = (0 if case == "permuted-loads" else 2,
                            0 if case == "permuted-stores" else 1)
                if not any((w["loads"], w["stores"]) == expected for w in kernel_workers):
                    raise RuntimeError(f"{key}: expected wide loads/stores {expected}, saw {kernel_workers}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.set_defaults(shuffle_seed=213)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--fresh-client", action="store_true")
    parser.add_argument("--guard", action="store_true")
    os.environ.update(LANE_ALIAS="0", LANE_STOP="0", LANE_OFFSET="0")
    stages = {}
    guarded = False
    flags = ("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else ()
    with ExitStack() as stack:
        def builder(args):
            nonlocal guarded
            guarded = args.guard
            stages.update(candidate=args.stage.resolve(), baseline=(args.baseline or args.stage).resolve())
            return corpus.builder(stack, args.fresh_client)

        def check(work, case, row):
            exercise(work, case)
            row["boundary_checks"] = sum(1 for _ in boundaries())
            row["guard_checks"] = 0
            run(work, CLANG, "-O2", *DISABLED, "-S", "-emit-llvm", "bench.ll", "-o", "disabled.ll")
            row["without_vectorizers"] = shape(work / "disabled.ll", metrics)
            if guarded:
                guard(work, case, stages[work.name.split("-", 1)[0]], flags)
                row["guard_checks"] = row["boundary_checks"]

        benchmark(description=__doc__, name="lanes", cases=corpus.CASES, source=corpus.source,
                  metrics=metrics, machine_metrics=machine_metrics, count_env=COUNT,
                  validate=validate, verify=verify, driver=DRIVER, link_flags=flags,
                  backend_pairs=PAIRS, builder_factory=builder, parser=parser, extra_checks=check)


if __name__ == "__main__":
    main()
