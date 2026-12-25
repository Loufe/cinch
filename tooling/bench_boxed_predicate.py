#!/usr/bin/env python3
"""CT-203: compare actual function-pointer guards in a shared closure family.

The selector is also used in a one-off probe with a partially applied machine
operation. Keep this escape live by seeding the checksum with the probe result.
The hot worker receives only the closed family. Check this in the emitted IR.
"""
import re
import sys

import bench_boolean_dispatch as boolean
from callback_benchmark import benchmark

CASES = ("unique", "inverse", "computed", "split")


def source(case):
    predicates = []
    for i, name in enumerate(boolean.TARGETS):
        value = (i == 2 or (case == "split" and i == 1)) != (case == "inverse")
        predicates.append((name, f"eq-i64 x {9 + i}" if case == "computed" else str(value)))
    helpers = """
#[noinline]
choose: I64 -> (I64 -> Bool)
choose tag =
  if eq-i64 tag 0 then alpha else if eq-i64 tag 1 then beta else
  if eq-i64 tag 2 then gamma else delta

#[noinline]
probe: (I64 -> Bool) -> I64 -> Bool
probe other tag =
  let f = if eq-i64 tag 0 then other else choose tag in
  f 11
"""
    arg = "11" if case == "computed" else "n"
    body = f"wrapping-add-i64 n (if chosen {arg} then 19 else 7)"
    initial = "(if probe (eq-i64 count) (bit-and-i64 count 3) then 1 else 0)"
    return boolean.render(predicates, body, "invoke (choose tag) n", helpers=helpers, initial=initial)


def validate(case, count, outputs):
    tag = count % 4
    accepted = {"unique": {2}, "inverse": {0, 1, 3}, "computed": {2}, "split": {1, 2}}
    seed = count == 11 if tag == 0 else tag in accepted[case]
    expected = (boolean.checksum(case, count) + int(seed) * pow(33, count, 1 << 64)) % (1 << 64)
    return outputs == [expected, 0]


def metrics(ir):
    worker = "\n".join(re.findall(
        r'^define [^\n]*@"?cinch\.typed\.m\.Main\.invoke(?:#[\w.]+)?"?\(.*?^}',
        ir, re.M | re.S))
    guards = re.findall(r"\.Main\.(alpha|beta|gamma|delta)\.app\b", worker)
    return dict(**boolean.metrics(ir), pointer_guards=len(guards), exceptional_guards=guards.count("gamma"))


def verify(results, require_fold):
    for name, row in results.items():
        raw = row["raw"]
        if not raw["pointer_guards"] or raw["indirect_calls"]:
            raise RuntimeError(f"{name}: expected devirtualization on boxed closures, got {raw}")
        if require_fold and name.startswith("candidate-") and not name.endswith("split"):
            if raw["pointer_guards"] != 1 or raw["exceptional_guards"] != 1 or raw["target_calls"]:
                raise RuntimeError(f"{name}: expected one exceptional predicate test, got {raw}")


if __name__ == "__main__":
    benchmark(description=__doc__, name="boxed-predicate", driver=boolean.DATA / "boolean-dispatch.c", cases=CASES,
              source=source, metrics=metrics, count_env="BOOLEAN_COUNT",
              validate=validate, verify=verify,
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ())
