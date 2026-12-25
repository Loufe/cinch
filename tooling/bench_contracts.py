#!/usr/bin/env python3
"""Measure a consuming update, retained control and direct checksum.

The timed region includes the traversal and checksum of each produced chunk.
Allocation counts include the producer. --traffic replays the emitted client
separately to count list field reads and uniqueness checks before LLVM.
"""
import argparse
from contextlib import ExitStack
from functools import partial
import os
import sys

import contract_workload as corpus
from callback_benchmark import benchmark, sample
from chunk_benchmark import boundaries, header_blocks, verify_sources
from contract_traffic import replay


def environment(chunk, stop, select):
    return {corpus.CHUNK: str(chunk), corpus.STOP: str(stop), corpus.SELECT: str(select)}


def metrics(ir):
    return dict(uniqueness_sites=ir.count("call i1 @cinch.typed.rc.unique("),
                node_allocations=ir.count("call ptr @cinch.typed.alloc.ctor.16("))


def check(work, case, row, stage, flags, traffic):
    row["boundaries"] = probes = []
    row["timing_environment"] = environment(int(os.environ[corpus.CHUNK]), 0, 1)
    for select in ((1, 0) if case == "choice" else (1,)):
        for n, chunk, stop in boundaries():
            params = dict(chunk=chunk, stop=stop, select=select)
            counters = sample(work, n, case, True, corpus.COUNT,
                              partial(corpus.validate, **params), extra_env=environment(**params))
            probes.append(dict(count=n, **params, counters=counters, blocks=header_blocks(counters),
                               budget=corpus.expected_blocks(case, n, **params)))
    if traffic:
        replay(work, stage, flags, probes, corpus, case, environment)


def verify(results, require_fold):
    verify_sources(corpus, results)
    for key, row in results.items():
        side, case = key.split("-", 1)
        for probe in row["boundaries"]:
            n, stop = probe["count"], probe["stop"]
            done = min(n, stop or n)
            selected = case != "choice" or probe["select"]
            if require_fold and side == "candidate" and probe["blocks"] != probe["budget"]:
                raise RuntimeError(f"{key}: allocation budget mismatch {probe}")
            if "field_reads" not in probe:
                continue
            passes = dict(manual=1, observed=1, retained=3).get(case, 2)
            if probe["field_reads"] != (2 * passes * done if selected else 0):
                raise RuntimeError(f"{key}: unexpected client field reads {probe}")
            updated = done if selected and case not in ("manual", "observed") else 0
            if probe["unique"] + probe["shared"] != updated:
                raise RuntimeError(f"{key}: missing reuse decision {probe}")
            produced = probe["budget"] - (done if case == "retained" else 0)
            if probe["blocks"] != produced + probe["shared"]:
                raise RuntimeError(f"{key}: copies do not explain allocations {probe}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chunk", type=int, default=corpus.DEFAULT_CHUNK)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--fresh-client", action="store_true")
    parser.add_argument("--traffic", action="store_true")
    parser.set_defaults(shuffle_seed=215)
    stages = {}
    trace = False
    flags = ("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else ()
    with ExitStack() as stack:
        def builder(args):
            nonlocal trace
            if not 0 < args.chunk < 2**63:
                parser.error("chunk must fit a positive I64")
            os.environ.update(environment(args.chunk, 0, 1))
            stages.update(candidate=args.stage.resolve(), baseline=(args.baseline or args.stage).resolve())
            trace = args.traffic
            return corpus.builder(stack, args.fresh_client)

        def extra_checks(work, case, row):
            check(work, case, row, stages[work.name.split("-", 1)[0]], flags, trace)

        benchmark(description=__doc__, name="contracts", cases=corpus.CASES, source=corpus.source,
                  metrics=metrics, count_env=corpus.COUNT, driver=corpus.DRIVER,
                  validate=lambda c, n, out: corpus.validate(c, n, out, chunk=int(os.environ[corpus.CHUNK])),
                  verify=verify, link_flags=flags, extra_checks=extra_checks,
                  builder_factory=builder, parser=parser)


if __name__ == "__main__":
    main()
