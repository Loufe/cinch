#!/usr/bin/env python3
"""CT-211. Compare discriminant order, exact early exits and time per input.

Use --baseline-compiler to hold the base stage fixed, --fresh-client to
include compiler startup in each client build, and --shuffle-seed to shuffle
sampling rounds reproducibly. Timing counts are logical rows even for chunk4.
The report records the entry decision separately from all nested switches.
"""
import argparse
from contextlib import ExitStack
from functools import partial
import gzip
import os
import re
import statistics
import sys

import discriminant_workload as corpus
from callback_benchmark import benchmark, run, sample, shape

COUNT = "BOOLEAN_COUNT"
STOP = "DISCRIMINANT_STOP"
VALUE = r"%[-.$\w]+"
ENTRY = re.compile(r"^(?:br i1|switch i\d+) (\S+?),")


def ir_metrics(ir, name, labels):
    match = re.search(r'^define [^\n]*?@"?' + re.escape(name) + r'"?\(([^\n]*)\)[^\n]*\{\n(.*?)^\}',
                      ir, re.S | re.M)
    if not match:
        raise RuntimeError(f"worker {name} disappeared")
    params, body = match.groups()
    args = re.findall(VALUE, params)
    # Follow the entry block and any unconditional jumps. Never count a
    # switch in a successor arm as evidence of key-first discrimination.
    blocks = {"": []}
    current = ""
    for line in body.splitlines():
        label = re.match(r"^([-.$\w]+):", line)
        if label:
            current = label[1]
            blocks[current] = []
        elif line.strip():
            blocks[current].append(line.strip())
    current = next((label for label, lines in blocks.items() if lines), "")
    deps = {}
    for i, arg in enumerate(args):
        # Clang can omit unused parameters but keeps the original SSA names.
        named = re.fullmatch(r"%arg(\d+)", arg)
        deps[arg] = {int(named[1]) if named else i}
    definitions = {}
    seen = set()
    first = ""
    while current not in seen:
        seen.add(current)
        for line in blocks[current]:
            assignment = re.match(f"({VALUE}) = (.*)", line)
            if assignment:
                lhs, rhs = assignment.groups()
                definitions[lhs] = rhs
                deps[lhs] = set().union(*(deps.get(x, set()) for x in re.findall(VALUE, rhs)))
            jump = re.match(r"br label %([-.$\w]+)", line)
            if jump:
                current = jump[1]
                break
            if ENTRY.match(line):
                first = line
                break
        if first:
            break
    cond = ENTRY.match(first)[1] if first else ""
    sources = sorted(deps.get(cond, ()))
    index = sources[0] if len(sources) == 1 else None
    profiles = re.findall(r"!prof !(\d+)", body)
    weights = [line for line in ir.splitlines()
               if any(line.startswith(f"!{i} = ") for i in profiles)]
    return dict(first_argument=index, first_discriminant=labels[index] if index is not None else None,
                first_decision=first, condition=definitions.get(cond, cond), argument_dependencies=sources,
                worker=name, worker_switches=body.count("switch "), worker_branches=body.count("br i1 "),
                worker_selects=body.count("select "), worker_loads=body.count("load "),
                worker_calls=len(re.findall(r"\bcall\b", body)), profile_metadata=weights)


def machine_metrics(work, name):
    symbols = run(work, "llvm-nm", "-S", "--defined-only", "bench.o").stdout
    match = re.search(r"^([0-9a-f]+) ([0-9a-f]+) [tT] (?:\.L)?" + re.escape(name) + "$", symbols, re.M)
    if not match:
        raise RuntimeError(f"missing object worker {name}")
    start, size = (int(value, 16) for value in match.groups())
    asm = run(work, "llvm-objdump", "-d", "--no-show-raw-insn",
              f"--start-address={start}", f"--stop-address={start + size}", "bench.o").stdout
    (work / "worker.asm").write_text(asm)
    lines = re.findall(r"^\s*[0-9a-f]+:\s+(.+)$", asm, re.M)
    if not lines:
        raise RuntimeError(f"cannot decode {name}")
    branches = [line for line in lines if line.startswith("j")]
    return dict(text_bytes=size, instructions=len(lines), jumps=len(branches),
                first_jump=next(iter(branches), None),
                first_test=next((x for x in lines if x.startswith(("test", "cmp", "bt"))), None),
                indirect_jumps=sum(bool(re.match(r"jmp\w*\s+\*", line)) for line in branches),
                calls=sum(x.startswith("call") for x in lines))


def check(work, case, row):
    name = "cinch.typed.m.Main." + corpus.worker(case)
    if f'@"{name}#b"(' in (work / "bench.ll").read_text():
        name += "#b"
    labels = corpus.arguments(case)
    for key, path in (("raw", "bench.ll"), ("optimized", "optimized.ll")):
        row[key].update(shape(work / path, lambda ir: ir_metrics(ir, name, labels)))
    row["machine"] = machine_metrics(work, name)
    row["median_emit_ms"] = statistics.median(b["emit_ns"] for b in row["builds"]) / 1e6
    row["stop_checks"] = {}
    # Exercise each lane of a four-row chunk, boundary transitions, the
    # scalar remainder, the last element and complete traversal.
    for stop in (0, 1, 2, 3, 4, 5, 7, 8, 63, 64, 65, 256, 257):
        record = {}

        def validate(kind, count, outputs):
            record["outputs"] = outputs
            return corpus.validate(kind, count, outputs, stop)

        record["allocation"] = sample(work, 257, case, True, COUNT, validate,
                                      extra_env={STOP: str(stop)})
        row["stop_checks"][stop] = record


def verify(results, require_fold):
    for key, row in results.items():
        side, case = key.split("-", 1)
        raw = row["raw"]
        if any(b["emitted_sha256"] != raw["sha256"] for b in row["builds"]):
            raise RuntimeError(f"{key}: repeated client builds changed IR")
        baseline = results.get("baseline-" + case)
        if side == "candidate" and baseline:
            if row["builds"][0]["provider_source_sha256"] != baseline["builds"][0]["provider_source_sha256"]:
                raise RuntimeError(f"{key}: provider sources differ")
            if row["stop_checks"] != baseline["stop_checks"]:
                raise RuntimeError(f"{key}: early exits or allocation counts changed")
        if require_fold:
            manual = case == "manual" or case in corpus.DIRECT
            selective = side == "candidate" and case in corpus.DEEP
            expect = "key" if manual or selective else "flag"
            if raw["first_discriminant"] != expect or (
                    expect == "key" and not raw["first_decision"].startswith("switch ")):
                raise RuntimeError(f"{key}: expected {expect} first, found {raw}")


def compress(work):
    binary = work / "bench"
    (work / "bench.gz").write_bytes(gzip.compress(binary.read_bytes(), compresslevel=3, mtime=0))
    binary.unlink()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.set_defaults(shuffle_seed=211)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--fresh-client", action="store_true")
    os.environ[STOP] = "0"
    with ExitStack() as stack:
        def extra_checks(work, case, row):
            stack.callback(compress, work)
            check(work, case, row)

        benchmark(description=__doc__, name="discriminant", cases=corpus.CASES,
                  source=corpus.source, metrics=lambda ir: {}, count_env=COUNT,
                  validate=corpus.validate, verify=verify, driver=corpus.DRIVER,
                  link_flags=("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else (),
                  # Keep LLVM's private .L labels in the client object so
                  # llvm-nm can give the exact extent of a #b worker.
                  builder_factory=lambda args: partial(corpus.builder(stack, args.fresh_client),
                                                       clang_flags=("-Wa,-L",)),
                  parser=parser, extra_checks=extra_checks)


if __name__ == "__main__":
    main()
