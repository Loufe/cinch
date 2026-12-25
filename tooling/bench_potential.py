#!/usr/bin/env python3
"""Measure frame allocation against potential on an imported binary tree.

One timing unit is a boxed input node. The clock covers expansion and
checksum, excluding the producer. Allocation stats include the producer,
which is measured independently. --check-potential emits extra candidate
clients with and without annotations and checks underfunded contracts.
The binaries used for paired timings always have identical bare sources.
"""
import argparse
from collections import Counter
from contextlib import ExitStack
import re
import statistics
import sys
import time

import potential_workload as corpus
from bench_shape_sharing import send, server
from callback_benchmark import benchmark, digest, sample
from chunk_benchmark import header_blocks, verify_sources


def metrics(ir):
    return dict(constructor_sites=len(re.findall(r"call ptr @cinch\.typed\.alloc\.ctor[.(]", ir)),
                uniqueness_sites=ir.count("call i1 @cinch.typed.rc.unique("))


def contracts(work, case, row, stage, compiler, fresh, rounds):
    """Compare release IR emission in alternating order against one saved layer."""
    provider = work.parent / "candidate-provider"
    layer = provider / "layer.cpk"
    key = digest(layer)
    if any(build["layer_sha256"] != key for build in row["builds"]):
        raise RuntimeError(f"{case}: changed provider layer")
    layers = [dict(cpk=str(layer), key=key, delta=str(provider / "delta.json"))]
    rate, base = corpus.coefficients(case)
    pairs = [("bare", None, None), ("exact", (rate, base), None)]
    rejects = [("low-rate", (rate - 1, base), f"requires rate {rate} at base {base}")]
    if base:
        rejects.append(("low-base", (rate, base - 1), f"empty path requires base {base}"))
    if rounds < 2:
        raise ValueError("at least two checker pairs required")
    row["contracts"] = records = []
    row["checker_pairs"] = rounds
    row["fresh_checker"] = fresh
    with ExitStack() as stack:
        resident = None if fresh else server(stack, provider, stage, compiler)
        # Exercise both paths before timing. A resident server may have to
        # materialize the imported interface on its very first request.
        for i in range(-1, rounds):
            tasks = pairs[::1 if i % 2 == 0 else -1]
            if i == rounds - 1:
                tasks += rejects
            for name, potential, expected in tasks:
                target = work / name
                target.mkdir(exist_ok=True)
                src, ir = target / "Main.cinch", target / "bench.ll"
                notes = target / "bench.ll.diagnostics"
                src.write_text(corpus.source(case, potential))
                notes.unlink(missing_ok=True)
                ir.unlink(missing_ok=True)
                start = time.perf_counter_ns()
                with ExitStack() as once:
                    client = resident or server(once, provider, stage, compiler)
                    try:
                        send(client, "Main", src, ir, layers, client="release-ir")
                    except RuntimeError:
                        diagnostic = notes.read_text()
                        # Stage 3 truncates the requested output before checking.
                        if not expected or expected not in diagnostic or (ir.exists() and ir.stat().st_size):
                            raise
                    else:
                        diagnostic = ""
                        if expected:
                            raise RuntimeError(f"{case}: unexpectedly accepted {potential}")
                elapsed = time.perf_counter_ns() - start
                emitted = digest(ir) if not expected else None
                if name == "bare" and emitted != row["raw"]["sha256"]:
                    raise RuntimeError(f"{case}: control emitted different release IR")
                records.append(dict(name=name, round=i, potential=potential, emit_ns=elapsed,
                                    diagnostic=diagnostic, source_sha256=digest(src),
                                    emitted_sha256=emitted))

    elapsed = {(r["round"], r["name"]): r["emit_ns"] for r in records}
    changes = [100 * (elapsed[i, "exact"] / elapsed[i, "bare"] - 1) for i in range(rounds)]
    row["checker_change_pct"] = statistics.quantiles(changes, n=4, method="inclusive")
    row["checker_medians_ns"] = {
        label: statistics.median(elapsed[i, label] for i in range(rounds))
        for label in ("bare", "exact")
    }


def check(work, case, row, timed_counts):
    rate, base = corpus.coefficients(case)
    row["potential"] = dict(rate=rate, base=base)
    row["probes"] = probes = []
    # Include uneven subtrees on both sides of full-tree sizes.
    counts = (0, 1, 2, 3, 4, 6, 7, 8, 30, 31, 32, 127, 257, 1023, 4097, 16381)
    for n in sorted(set(counts).union(timed_counts)):
        counters = row["allocation_checks"].get(n)
        if counters is None:
            counters = sample(work, n, case, True, corpus.COUNT, corpus.validate)
        frames = header_blocks(counters) - n
        bound = rate * n + base
        # Compare fault injections to the original branch specification too.
        correct = corpus.checksum(n)
        actual = corpus.checksum(n, 2) if case == "wrong" else correct
        semantic_error = actual != correct
        over_budget = frames > 2 * n + 1
        if frames != bound or semantic_error != (case == "wrong" and n > 0) or (
                over_budget != (case == "hidden" and n > 0)):
            raise RuntimeError(f"{case} n={n}: unexpected result {actual}, {frames} frames vs {bound}")
        probes.append(dict(count=n, counters=counters, frames=frames, bound=bound,
                           naive=n + 1, exceeds_naive=frames > n + 1,
                           checksum=actual, reference=correct, semantic_error=semantic_error,
                           exceeds_branch_budget=over_budget))


def verify(results, require_fold):
    verify_sources(corpus, results)
    for label, row in results.items():
        side, case = label.split("-", 1)
        if case in ("branch", "renamed") and not all(
                p["exceeds_naive"] for p in row["probes"] if p["count"]):
            raise RuntimeError(f"{label}: missing branching counterexample")
        if require_fold and side == "candidate" and case != "producer":
            rounds = row["checker_pairs"] + 1  # Includes the warmup pair.
            expected = Counter({"bare": rounds, "exact": rounds, "low-rate": 1})
            if corpus.coefficients(case)[1]:
                expected["low-base"] = 1
            if Counter(c["name"] for c in row.get("contracts", [])) != expected:
                raise RuntimeError(f"{label}: incomplete contract experiment")
            if any(
                    rec["emitted_sha256"] != row["raw"]["sha256"]
                    for rec in row["contracts"] if rec["name"] == "exact"):
                raise RuntimeError(f"{label}: expected checked contract with unchanged IR")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--fresh-client", action="store_true")
    parser.add_argument("--check-potential", action="store_true")
    parser.add_argument("--check-pairs", type=int, default=8,
                        help="timed emission pairs per checked workload, after one warmup")
    parser.set_defaults(shuffle_seed=196)
    flags = ("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else ()
    with ExitStack() as stack:
        def builder(args):
            nonlocal config
            config = args
            return corpus.builder(stack, args.fresh_client)

        def extra_checks(work, case, row):
            check(work, case, row, config.counts)
            if ((config.check_potential or config.require_fold) and case != "producer"
                    and work.name.startswith("candidate-")):
                stage = config.stage.resolve()
                compiler = config.compiler.resolve() if config.compiler else stage / "cinch"
                contracts(work, case, row, stage, compiler, config.fresh_client, config.check_pairs)

        config = None
        benchmark(description=__doc__, name="potential", cases=corpus.CASES, source=corpus.source,
                  metrics=metrics, count_env=corpus.COUNT, driver=corpus.DRIVER,
                  validate=corpus.validate, verify=verify, link_flags=flags,
                  extra_checks=extra_checks, builder_factory=builder, parser=parser)


if __name__ == "__main__":
    main()
