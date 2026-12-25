#!/usr/bin/env python3
"""CT-201: compare a closed effectful call, manual propagation and a mixed control.

Run with --baseline DIR to include a second Stage 3 snapshot. --compiler
overrides only the candidate executable (e.g. build/modules/cinch). Retain
sources, IR before/after LLVM, object disassembly and raw samples under --work.
"""
import re

from callback_benchmark import DATA, benchmark


def source(case):
    template = (DATA / "uniform-return.cinch.in").read_text()
    prefix, choices = template.split("-- begin indirect\n")
    indirect, rest = choices.split("-- begin local\n")
    local, loop = rest.split("-- end dispatch\n")
    template = prefix + (local if case.startswith("local") else indirect) + loop
    manual = case.endswith("manual")
    return (template.replace("{{other}}", "8" if case == "mixed" else "7")
            .replace("{{binding}}", "_unused" if manual else "result")
            .replace("{{consume}}", "1" if manual else
                     "if eq-i64 result 7 then 1 else record-miss n"))


def metrics(ir):
    return dict(miss_calls=len(re.findall(r'\bcall\b[^\n]*@"?uniform_miss"?\(', ir)))


def validate(case, count, outputs):
    expected = (count + 1) // 2 if case == "mixed" else 0
    return outputs == [count + 2 * expected, expected]


def verify(results, require_fold):
    for name, row in results.items():
        if name.endswith("mixed") and not row["raw"]["miss_calls"]:
            raise RuntimeError(f"{name}: control failed to expose a live miss edge")
        if (name.endswith("manual") or (require_fold and name == "candidate-uniform")) and row["raw"]["miss_calls"]:
            raise RuntimeError(f"{name}: unexpected miss edge")


if __name__ == "__main__":
    benchmark(description=__doc__, name="uniform-return",
              cases=("uniform", "manual", "mixed", "local", "local-manual"),
              source=source, metrics=metrics, count_env="UNIFORM_COUNT",
              validate=validate, verify=verify)
