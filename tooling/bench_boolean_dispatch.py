#!/usr/bin/env python3
"""CT-203: compare four-way predicate dispatch with a single identity test.

Pass --baseline DIR for paired builds against CT-202. The computed case
uses a fixed input so CT-202 can already fold each arm separately. Inspect
invoke before LLVM as LLVM can independently collapse a constant cascade.
The renamed variant puts predicate names in lexical order to test whether
the source selector still needs a table mapping to the compiler's tags.
"""
from functools import cache
import re
import sys

from callback_benchmark import DATA, benchmark

CASES = ("unique", "renamed", "inverse", "computed", "split", "effect", "manual", "inverse-manual")
TARGETS = ("alpha", "beta", "gamma", "delta")


def render(predicates, body, call, *, mask=3, effect=False, helpers="", initial="0"):
    template = (DATA / "boolean-dispatch.cinch.in").read_text()
    prefix, rest = template.split("-- begin predicate\n")
    predicate, loop = rest.split("-- end predicate\n")
    definitions = [predicate.replace("{{name}}", name).replace("{{result}}", result)
                   for name, result in predicates]
    return ((prefix + "\n".join(definitions) + helpers + loop)
            .replace("{{choice}}", "(I64 -> {{io}}Bool)" if predicates else "I64")
            .replace("{{io}}", "[IO] " if effect else "")
            .replace("{{body}}", body)
            .replace("{{mask}}", str(mask))
            .replace("{{call}}", call)
            .replace("{{bind}}", "do\n    value <- step n" if effect else "let value = step n in")
            .replace("{{run}}", "total <- loop count 0" if effect else f"let total = loop count {initial}"))


def source(case):
    manual = case.endswith("manual")
    inverse = case.startswith("inverse")
    effect = case == "effect"
    yes, no = (7, 19) if inverse and manual else (19, 7)
    targets = sorted(TARGETS) if case == "renamed" else TARGETS
    definitions = []
    if not manual:
        for i, name in enumerate(targets):
            result = str((i == 2 or (case == "split" and i == 1)) != inverse)
            if case == "computed":
                result = f"eq-i64 x {9 + i}"
            if effect:
                result = f"do\n  _seen <- visit x {i}\n  {result}"
            definitions.append((name, result))
    dispatch = (f"(if eq-i64 tag 0 then {targets[0]} else if eq-i64 tag 1 then {targets[1]} "
                f"else if eq-i64 tag 2 then {targets[2]} else {targets[3]})")
    condition = "chosen 11" if case == "computed" else "chosen n"
    if manual:
        condition = "eq-i64 chosen 2"
    if effect:
        condition = "answer"
    body = f"wrapping-add-i64 n (if {condition} then {yes} else {no})"
    if effect:
        body = "do\n  answer <- chosen n\n  " + body
    return render(definitions, body, "invoke tag n" if manual else f"invoke {dispatch} n", effect=effect)


@cache
def checksum(case, count):
    accepted = {2}
    if case.startswith("inverse"):
        accepted = {0, 1, 3}
    if case == "split":
        accepted = {1, 2}
    total = 0
    for n in range(count, 0, -1):
        contribution = 19 if n % 4 in accepted else 7
        total = (total * 33 + n + contribution) & ((1 << 64) - 1)
    return total


def validate(case, count, outputs):
    return outputs == [checksum(case, count), count if case == "effect" else 0]


def metrics(ir, targets=TARGETS):
    def definitions(name):
        return "\n".join(re.findall(
            rf'^define [^\n]*@"?cinch\.typed\.m\.Main\.{name}(?:#[\w.]+)?"?\(.*?^}}',
            ir, re.M | re.S))

    worker = definitions("invoke")
    loop = definitions("loop")
    step = definitions("step")
    # Count only comparisons on the incoming target identity. The branch
    # consuming a returned Bool may also contain an icmp against zero.
    checks = re.findall(r'icmp (?:eq|ne) i64 %arg0,|\.prim\.eqI64"?\(i64 %arg0,', worker)
    targets = "|".join(targets)
    return dict(worker_present=bool(worker), identity_checks=len(checks),
                worker_switches=worker.count("switch i"), worker_branches=worker.count("br i1 "),
                target_calls=len(re.findall(rf"\bcall\b[^\n]*\.Main\.(?:{targets})\b", worker)),
                indirect_calls=len(re.findall(r"\bcall\b[^\n]*(?:@__apply[.\d]*|%[\w.]+)\(", worker)),
                visit_calls=len(re.findall(r'\bcall\b[^\n]*@"?boolean_visit"?\(', ir)),
                step_branches=step.count("br i1 "), step_tables=step.count("@switch.table"),
                loop_selects=loop.count("select i1 "), loop_branches=loop.count("br i1 "),
                loop_switches=loop.count("switch i"), loop_tables=loop.count("@switch.table"))


def verify(results, require_fold):
    for name, row in results.items():
        raw = row["raw"]
        if name.endswith("-effect") and not raw["visit_calls"]:
            raise RuntimeError(f"{name}: missing observable effects")
        positive = name in ("candidate-unique", "candidate-renamed", "candidate-inverse", "candidate-computed")
        if name.endswith("-manual") or (require_fold and positive):
            if (not raw["worker_present"] or raw["identity_checks"] != 1 or
                    raw["worker_switches"] or raw["target_calls"] or raw["indirect_calls"]):
                raise RuntimeError(f"{name}: expected one identity comparison in invoke, got {raw}")


if __name__ == "__main__":
    benchmark(description=__doc__, name="boolean-dispatch", cases=CASES,
              source=source, metrics=metrics, count_env="BOOLEAN_COUNT",
              validate=validate, verify=verify,
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ())
