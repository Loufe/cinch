#!/usr/bin/env python3
"""Measure ordered pairs of independent, resumable actions.

The timed unit is one tick of both streams. The interval includes the
first join and pool startup. Report chunk size and worker budget alongside
timings. Use separate output directories for each configuration.
"""
import argparse
from contextlib import ExitStack
from functools import partial
import os
import re
import sys

import continuation_workload as corpus
from callback_benchmark import benchmark, sample
from chunk_benchmark import boundaries, header_blocks, verify_sources


def metrics(ir):
    workers = {}
    for match in re.finditer(r'^define [^\n]*?@"?([^"(]+)"?\([^\n]*\{\n(.*?)^}', ir, re.S | re.M):
        name, body = match.groups()
        if not re.search(r'call i64 @cinch_(?:seq_)?par_both\(', body):
            continue
        entry = re.split(r'^[-.\w]+:', body.removeprefix('entry:\n'), flags=re.M)[0]
        workers[name] = dict(
            entry_slots=len(re.findall(r'alloca \[2 x i64\]', entry)),
            total_slots=len(re.findall(r'alloca \[2 x i64\]', body)),
            closures=body.count('call ptr @cinch.typed.alloc.closure('),
            pairs=body.count('call ptr @cinch.typed.alloc.ctor.16('),
        )
    return dict(join_workers=workers, joins=len(workers))


def environment(threads, chunk, stop):
    return {"CINCH_THREADS": str(threads), corpus.CHUNK: str(chunk), corpus.STOP: str(stop)}


def check(work, case, row):
    row["timing_environment"] = environment(int(os.environ["CINCH_THREADS"]), int(os.environ[corpus.CHUNK]), 0)
    row["boundaries"] = []
    for threads in (1, 2):
        for n, chunk, stop in boundaries():
            counters = sample(work, n, case, True, corpus.COUNT,
                              partial(corpus.validate, stop=stop, chunk=chunk),
                              extra_env=environment(threads, chunk, stop))
            row["boundaries"].append(dict(threads=threads, count=n, chunk=chunk,
                                          stop=stop, counters=counters))


def stress(work, case, row):
    # The program thread uses a runtime-reserved stack independent of
    # the shell stack limit. A fresh two-word alloca on each back edge
    # would need over 4 MiB even before counting the callback frames.
    n = 300_001
    row["stack_checks"] = []
    for threads in (1, 2):
        env = dict(environment(threads, 1, 0), CINCH_STACK_SIZE="1M")
        counters = sample(work, n, case, True, corpus.COUNT, partial(corpus.validate, chunk=1),
                          extra_env=env)
        if header_blocks(counters) != 1:
            raise RuntimeError(f"{case}: unbounded allocation in stack replay: {counters}")
        row["stack_checks"].append(dict(environment=env, count=n, counters=counters))


def verify(results, require_fold):
    verify_sources(corpus, results, (("effect/parallel", corpus.rounds_source()),))
    for key, row in results.items():
        side, case = key.split("-", 1)
        parallel = case in ("parallel", "renamed", "rounds")
        workers = row["raw"]["join_workers"]
        if bool(workers) != parallel:
            raise RuntimeError(f"{key}: unexpected parallel join set {workers}")
        if side == "candidate" and require_fold:
            for probe in row["boundaries"]:
                n, chunk = probe["count"], probe["chunk"]
                steps = (min(n, probe["stop"] or n) + chunk - 1) // chunk
                # The generic scheduler retains two Results, a checkpoint
                # and the pair on every success. Its final state costs four.
                budget = 4 + 4 * steps if case == "rounds" else 1
                if header_blocks(probe["counters"]) > budget:
                    raise RuntimeError(f"{key}: exceeded {budget} managed blocks, got {probe}")
            for name, worker in workers.items():
                if worker["total_slots"] != 1 or worker["entry_slots"] != 1 or worker["closures"]:
                    raise RuntimeError(f"{name}: expected one fixed slot and no heap closures, got {worker}")
                if case != "rounds" and worker["pairs"]:
                    raise RuntimeError(f"{name}: expected one fixed slot and no boxed pair or closures, got {worker}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--threads", type=int, default=2)
    parser.add_argument("--chunk", type=int, default=corpus.DEFAULT_CHUNK)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--fresh-client", action="store_true")
    parser.set_defaults(shuffle_seed=214)
    with ExitStack() as stack:
        stress_enabled = False

        def builder(args):
            nonlocal stress_enabled
            stress_enabled = args.require_fold
            if min(args.threads, args.chunk) <= 0:
                parser.error("chunk and threads must be positive")
            os.environ.update(environment(args.threads, args.chunk, 0))
            return corpus.builder(stack, args.fresh_client)

        def exercise(work, case, row):
            check(work, case, row)
            if work.name.startswith("candidate-") and case in ("parallel", "renamed") and stress_enabled:
                stress(work, case, row)

        benchmark(description=__doc__, name="continuations", cases=corpus.CASES,
                  source=corpus.source, metrics=metrics, count_env=corpus.COUNT,
                  validate=lambda c, n, out: corpus.validate(c, n, out, chunk=int(os.environ[corpus.CHUNK])),
                  verify=verify, driver=corpus.DRIVER, extra_checks=exercise,
                  link_flags=("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else (),
                  builder_factory=builder, parser=parser)


if __name__ == "__main__":
    main()
