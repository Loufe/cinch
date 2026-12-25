#!/usr/bin/env python3
"""CT-212. Measure consumer-selected folds, including exact demand at Halt.

With --halt, --counts denotes accepted visits and the source stays live.
Otherwise each count is the number of source items, excluding the EOF read.
Both modes check empty inputs, skips, chunk boundaries, full traversals and
consumer stops independently of the timed runs. Use different --work paths
when retaining both reports. The shared harness calls each timed unit a callback.
"""
import argparse
from contextlib import ExitStack
from functools import lru_cache
import os
import re
import statistics
import sys

import bundle_workload as corpus
from callback_benchmark import DATA, benchmark, sample

COUNT = "BUNDLE_COUNT"
STOP = "BUNDLE_STOP"
HALT = "BUNDLE_HALT_RUN"
GROUP = "BUNDLE_GROUPED"
REQUIRE = "BUNDLE_REQUIRE_SELECTION"


@lru_cache(None)
def expected(filtered, count, stop):
    """Model the accepted sequence independently of the runner's lane width."""
    checksum = visits = 0
    for value in range(count, 0, -1):
        if filtered and value % 4 == 0:
            continue
        checksum = (33 * checksum + value) & ((1 << 64) - 1)
        visits += 1
        if visits == stop:
            return checksum, count - value + 1, visits
    # Even stopping at the last accepted item must not observe EOF.
    return checksum, count + 1, visits


def validate(case, count, outputs, stop=0):
    return tuple(outputs) == expected(case.endswith("-filter"), count, stop)


def timed_validate(case, count, outputs, *, halt):
    if count and halt:
        return validate(case, 2 * count + 8, outputs, count)
    return validate(case, count, outputs)


def timing_env(halt):
    return {REQUIRE: "0", GROUP: "1", STOP: "0", HALT: str(int(halt))}


def metrics(ir):
    bodies = re.findall(r'^define [^\n]*?@"?([^"(]+)"?\([^\n]*\{\n(.*?)^\}', ir, re.M | re.S)
    # Follow the client entry through direct calls, static closure payloads
    # and .app target addresses. A closure passed to an opaque callee remains
    # conservatively live. Unreferenced definitions do not count.
    nodes = dict(bodies)
    nodes.update(re.findall(r'^@"?([^" ]+)"? = (.*)$', ir, re.M))
    pending = ["cinch.typed.main"]
    seen = set()
    while pending:
        name = pending.pop()
        if name in seen or name not in nodes:
            continue
        seen.add(name)
        pending.extend(re.findall(r'@"?([-.$#\w]+)', nodes[name]))
    workers = {name: body for name, body in bodies if name in seen and
               name.startswith(("cinch.typed.m.Main.", "cinch.typed.i.", "cinch.typed.main"))}
    runners = sorted(set(re.findall(r"cinch\.typed\.m\.Main\.(scalar|four|stride)(?!\w)",
                                    "\n".join(workers))))
    code = "\n".join(workers.values())
    calls = re.findall(r'\bcall\b[^\n]*?@"?([^"(]+)"?\(', code)
    return dict(runners=runners, lane_sites=sum(bool(re.search(r"Main\.(lane|advance)", c)) for c in calls),
                selector_sites=calls.count("bundle_grouped"),
                sample_sites=sum("fixture/provider.sample" in callee for callee in calls),
                visit_sites=calls.count("bundle_visit"),
                apply_sites=sum(callee.startswith("__apply") for callee in calls),
                allocations=sum("alloc.ctor" in callee for callee in calls),
                workers=list(workers), worker_branches=code.count("br i1 "))


def demands():
    for count in (0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17):
        yield count, 0
        yield count, 1
    # 257 has 193 accepted items after filtering. Check the last visit,
    # one beyond it, and each possible early-stop lane in several chunks.
    for stop in (0, 1, 2, 3, 4, 5, 7, 8, 9, 63, 64, 65, 192, 193, 194, 256, 257, 258):
        yield 257, stop


def check(work, case, row, halt):
    row["timed_unit"] = "accepted visit" if halt else "source item"
    row["median_emit_ms"] = statistics.median(b["emit_ns"] for b in row["builds"]) / 1e6
    row["demand_checks"] = []
    selections = (0, 1) if case.startswith("opaque") else (0,)
    for count, stop, grouped in ((n, s, g) for n, s in demands() for g in selections):
        record = dict(count=count, stop=stop, grouped=grouped)

        def observe(kind, n, outputs):
            record["checksum"], record["reads"], record["visits"] = outputs
            return validate(kind, n, outputs, stop)

        env = {STOP: str(stop), HALT: "0", GROUP: str(grouped), REQUIRE: str(int(len(selections) == 2))}
        record["allocation"] = sample(work, count, case, True, COUNT, observe, extra_env=env)
        row["demand_checks"].append(record)


def verify(results, require_fold):
    providers = set()
    for key, row in results.items():
        providers.update(b["provider_source_sha256"] for b in row["builds"])
        if any(b["emitted_sha256"] != row["raw"]["sha256"] for b in row["builds"]):
            raise RuntimeError(f"{key}: repeated client builds changed emitted IR")
        raw = row["raw"]
        if not raw["sample_sites"] or not raw["visit_sites"]:
            raise RuntimeError(f"{key}: cannot trace read and visit from client entry")
        side, case = key.split("-", 1)
        runner = case.removesuffix("-filter")
        live = set(raw["runners"])
        if runner == "opaque":
            if live != {"scalar", "four"} or raw["selector_sites"] != 1:
                raise RuntimeError(f"{key}: runtime choice lost a runner or selector")
        elif side == "candidate" and require_fold:
            target = {"scalar": "scalar", "straight": "scalar", "chunk4": "four",
                      "renamed": "stride", "lanes": "four"}.get(runner)
            if target:
                width = 1 if target == "scalar" else 4
                inlined = max(raw["lane_sites"], raw["sample_sites"]) == width
                if live - {target} or (target not in live and not inlined):
                    raise RuntimeError(f"{key}: expected only {target} reachable, got {live}")
                # Runner selection alone still boxes each producer step.
                # Exercise every stop position, including empty input and EOF.
                for check in row["demand_checks"]:
                    if "header-blocks=0" not in check["allocation"].split():
                        raise RuntimeError(f"{key}: allocation in specialized traversal {check}")
    if len(providers) != 1:
        raise RuntimeError("different source providers in paired run")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.set_defaults(shuffle_seed=212)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--fresh-client", action="store_true")
    parser.add_argument("--halt", action="store_true", help="time early exits, count accepted visits")
    with ExitStack() as stack:
        def make_builder(args):
            os.environ.update(timing_env(args.halt))
            return corpus.builder(stack, args.fresh_client)

        def timed(case, count, outputs):
            return timed_validate(case, count, outputs, halt=os.environ[HALT] == "1")

        benchmark(description=__doc__, name="bundle", cases=corpus.CASES, source=corpus.source,
                  metrics=metrics, count_env=COUNT, validate=timed, verify=verify,
                  driver=DATA / "bundle-driver.c",
                  link_flags=("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else (),
                  builder_factory=make_builder, parser=parser,
                  extra_checks=lambda w, c, r: check(w, c, r, os.environ[HALT] == "1"))


if __name__ == "__main__":
    main()
