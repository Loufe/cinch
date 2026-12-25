#!/usr/bin/env python3
"""CT-203: isolate selector remapping in closed predicate sets.

Use --baseline DIR for paired builds and --shuffle-seed 203 to reproduce
sampling order. Compare loop_tables, loop_branches and object_text_bytes
with manual tag tests. For 3 and 5 arms, excess mask values intentionally
take the final arm. Sparse and competing choices are diagnostic controls.
"""
from functools import cache
import re
import sys

import bench_boolean_dispatch as boolean
from callback_benchmark import DATA, benchmark

# The names order differently from their positions in each selector. The
# exceptional predicate is at index 1. In the 5-arm family only it is false.
FAMILIES = {
    3: ("beta", "gamma", "alpha"),
    4: ("beta", "delta", "alpha", "gamma"),
    5: ("gamma", "delta", "alpha", "epsilon", "beta"),
    8: ("gamma", "delta", "alpha", "zeta", "epsilon", "beta", "theta", "eta"),
}
CASES = ("dense3", "manual3", "dense4", "manual4", "inverse5", "manual5",
         "dense8", "manual8", "sparse4", "competing4")


def selector(names, keys):
    choice = names[-1]
    for key, name in reversed(list(zip(keys, names[:-1]))):
        choice = f"if eq-i64 tag {key} then {name} else {choice}"
    return f"({choice})"


def source(case):
    width = int(case[-1])
    names = FAMILIES[width]
    manual = case.startswith("manual")
    mask = 15 if case == "sparse4" else (1 << (width - 1).bit_length()) - 1
    keys = (0, 5, 11) if case == "sparse4" else range(width - 1)
    definitions = []
    if not manual:
        for i, name in enumerate(names):
            value = (i == 1) != (width == 5)
            definitions.append((name, str(value)))
    condition = "eq-i64 chosen 1" if manual else "chosen n"
    yes, no = (7, 19) if manual and width == 5 else (19, 7)
    body = f"wrapping-add-i64 n (if {condition} then {yes} else {no})"
    call = "invoke tag n" if manual else f"invoke {selector(names, keys)} n"
    if case == "competing4":
        # Both call sites reach the same worker but assign opposite ordinals.
        other = selector(names[::-1], keys)
        call = (f"if eq-i64 (bit-and-i64 n 4) 0 then {call}\n"
                f"  else invoke {other} (wrapping-add-i64 n 1)")
    return boolean.render(definitions, body, call, mask=mask)


@cache
def checksum(case, count):
    width = int(case[-1])
    period = 16 if case == "sparse4" else 8 if width > 4 else 4
    total = 0
    for n in range(count, 0, -1):
        reverse = case == "competing4" and n % 8 >= 4
        special = 5 if case == "sparse4" else 2 if reverse else 1
        accepted = (n % period == special) != (width == 5)
        total = (total * 33 + n + int(reverse) + (19 if accepted else 7)) & ((1 << 64) - 1)
    return total


def validate(case, count, outputs):
    return outputs == [checksum(case, count), 0]


def metrics(ir):
    row = boolean.metrics(ir, FAMILIES[8])
    # Record actual permutation(s) as well as table references. A table
    # may be shared between the exported loop and an inlined copy.
    tables = re.findall(
        r'^@["]?switch\.table\.[^\n]*?\[\d+ x i64\] \[([^\]]+)\]', ir, re.M)
    row["selector_tables"] = [[int(v) for v in re.findall(r"i64 (-?\d+)", table)] for table in tables]
    row["selector_bytes"] = sum(len(table) * 8 for table in row["selector_tables"])
    return row


def verify(results, require_fold):
    for name, row in results.items():
        raw, optimized = row["raw"], row["optimized"]
        if not raw["worker_present"]:
            raise RuntimeError(f"{name}: no independent worker to compare")
        if "-manual" in name and (raw["identity_checks"] != 1 or optimized["loop_tables"]):
            raise RuntimeError(f"{name}: unexpected manual dispatch")
        if require_fold and name in ("candidate-dense4", "candidate-dense8"):
            if (optimized["loop_tables"] or optimized["step_tables"] or raw["target_calls"]
                    or raw["indirect_calls"] or raw["identity_checks"] != 1):
                raise RuntimeError(f"{name}: dense selector still requires a table or calls")


if __name__ == "__main__":
    benchmark(description=__doc__, name="selector-order", cases=CASES,
              source=source, metrics=metrics, count_env="BOOLEAN_COUNT",
              validate=validate, verify=verify, driver=DATA / "boolean-dispatch.c",
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ())
