#!/usr/bin/env python3
"""CT-202: compare pure constant-input dispatch with manual lookup and dynamic controls.

Use --baseline DIR for paired builds and --shuffle-seed 202 for randomized
rounds. The lookup worker adds a dynamic operand after the call to retain a
separate worker. Tail measures the case where the baseline moves dispatch
into the loop. Each manual comparison uses the same checksum and call shape.
"""
from functools import cache
import re
import sys

from callback_benchmark import DATA, benchmark

CASES = ("lookup", "manual", "capture", "dynamic", "tail", "tail-manual")


def source(case):
    template = (DATA / "callback-lookup.cinch.in").read_text()
    worker = """#[noinline]
invoke: (I64 -> I64) -> I64 -> I64
invoke chosen n = wrapping-add-i64 (chosen 11) n"""
    dispatch = "invoke (if even then left else right) n"
    if case == "manual":
        worker = """#[noinline]
invoke: Bool -> I64 -> I64
invoke even n = wrapping-add-i64 (if even then 23 else 55) n"""
        dispatch = "invoke even n"
    elif case == "capture":
        dispatch = "invoke (if even then left else offset n) n"
    elif case == "dynamic":
        worker = worker.replace("chosen 11", "chosen n")
    elif case == "tail":
        worker = """#[noinline]
invoke: (I64 -> I64) -> I64
invoke chosen = chosen 11"""
        dispatch = "invoke (if even then left else right)"
    elif case == "tail-manual":
        worker = ""
        dispatch = "if even then 23 else 55"
    return template.replace("{{worker}}", worker).replace("{{dispatch}}", dispatch)


@cache
def checksum(case, count):
    # Independent reference, outside measured samples. Each iteration contributes
    # a distinct power of 33 so swapping the two targets changes even-size runs.
    total = 0
    tail = case.startswith("tail")
    for n in range(count, 0, -1):
        operand = n if case == "dynamic" else 11
        if n % 2 == 0:
            value = operand + 12
        elif case == "capture":
            value = operand + n
        else:
            value = operand * 5
        total = (total * 33 + value + (0 if tail else n)) & ((1 << 64) - 1)
    return total


def validate(case, count, outputs):
    return outputs == [checksum(case, count)]


def metrics(ir):
    # Limit counts to application code. The module also contains generic ABI
    # stubs with indirect calls that do not execute inside the measured loop.
    functions = re.findall(r"^define [^\n]*@\"?cinch\.typed\.(?:m\.Main\.|main\b).*?^}", ir, re.M | re.S)
    calls = re.findall(r"\bcall\b[^\n]*?@\"?cinch\.typed\.m\.Main\.(left|right|offset|invoke)\b",
                       "\n".join(functions))
    # Ignore the IO startup call in main. Falling back to an indirect call
    # inside invoke or loop must not count as successful propagation.
    hot = "\n".join(f for f in functions if re.search(r"\.Main\.(loop|step|invoke)\b", f.splitlines()[0]))
    indirect = re.findall(r'\bcall\b[^\n]*?(?:@__apply[.\d]*|%[\w.]+)\(', hot)
    return dict(target_calls=len(calls) - calls.count("invoke"), worker_calls=calls.count("invoke"),
                capture_calls=calls.count("offset"), indirect_calls=len(indirect))


def verify(results, require_fold):
    for name, row in results.items():
        raw = row["raw"]
        calls = raw["target_calls"] + raw["indirect_calls"]
        if name.endswith("manual") and calls:
            raise RuntimeError(f"{name}: manual lookup still calls callbacks")
        if name in ("baseline-lookup", "baseline-tail") and not raw["target_calls"]:
            raise RuntimeError(f"{name}: no target calls to compare against")
        if require_fold and name in ("candidate-lookup", "candidate-tail") and calls:
            raise RuntimeError(f"{name}: constant input still reaches callback")
        if require_fold and name == "candidate-capture" and calls != raw["capture_calls"]:
            raise RuntimeError(f"{name}: dynamic capture prevented folding the independent arm")


if __name__ == "__main__":
    benchmark(description=__doc__, name="callback-lookup", cases=CASES,
              source=source, metrics=metrics, count_env="LOOKUP_COUNT",
              validate=validate, verify=verify,
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ())
