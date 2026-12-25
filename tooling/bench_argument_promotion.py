#!/usr/bin/env python3
"""CT-206: compare promoting fields of immutable arguments with hand-written scalar calls.

Use --baseline DIR to pair against an earlier stage. The bridge cases test
whether promotion crosses one or two noinline wrappers. Bridge-manual moves
field loads to a boxed caller. The argument control observes an IO
action whose result occupies a field the consumer never reads.

Compare wide with parameter for a case expression versus a parameter pattern,
wide with computed for different unused inputs, and computed with named for
field projections versus constructor matching. Named reads include repeated,
reordered and conditional uses. --require-fold checks direct promotion for
unconditional uses and rejects eager scalarization of branch-only payloads.
"""
from functools import cache
import re
import sys

from callback_benchmark import DATA, benchmark

NAMED = ("named", "named-renamed", "named-repeat", "named-reverse", "named-mixed")
CONDITIONAL = ("partial", "named-hidden", "named-conditional")
CHAINS = ("bridge-chain", "bridge-reverse")
FORWARD = ("bridge",) + CHAINS
BOXED = ("bridge-branch", "bridge-effect", "bridge-escape", "bridge-double", "bridge-unknown")
EFFECTS = ("effect", "argument", "bridge-effect")
POSITIVES = ("wide", "renamed", "sixteen", "parameter", "computed", "effect", "argument") + NAMED + FORWARD
CASES = POSITIVES + CONDITIONAL + ("manual", "bridge-manual") + BOXED


def score(x, y, z):
    return f"wrapping-sub-i64 (wrapping-add-i64 (wrapping-mul-i64 {x} 7) {y}) (wrapping-mul-i64 {z} 2)"


def wrappers(case, record):
    inner = "consume (row.f0) (row.f3) (row.f7)" if case == "bridge-manual" else "consume row"
    helpers = ""
    result = "I64"
    body = f"wrapping-add-i64 ({inner}) 1"
    if case == "bridge-branch":
        body = f"if eq-i64 (bit-and-i64 (row.f0) 1) 0 then {body} else row.f0"
    elif case == "bridge-effect":
        result = "[IO] I64"
        body = f"do\n  _seen <- visit (row.f0) (bit-and-i64 (row.f0) 3)\n  {body}"
    elif case == "bridge-escape":
        helpers = "\n#[noinline]\nkeep: Row -> Row\nkeep row = row\n"
        body = "wrapping-add-i64 (consume (keep row)) 1"
    elif case == "bridge-double":
        helpers = "\n#[noinline]\nother: Row -> I64\nother row = wrapping-sub-i64 (row.f3) (row.f0)\n"
        body = "wrapping-add-i64 (consume row) (other row)"
    elif case == "bridge-unknown":
        helpers = ("\n#[noinline]\napply: Row -> I64\n"
                   "apply row = case array/get (array/from-list [consume]) 0 of\n"
                   "  Some operation -> operation row\n  None -> 0\n")
        body = "wrapping-add-i64 (apply row) 1"
    helpers += f"\n#[noinline]\nbridge: Row -> {result}\nbridge row = {body}\n"
    if case in CHAINS:
        helpers += "\n#[noinline]\nrelay: Row -> I64\nrelay row = wrapping-add-i64 (bridge row) 1\n"
        return helpers, "relay " + record
    return helpers, "bridge " + record


def source(case):
    projection = "named-reverse" if case == "bridge-reverse" else case
    width = 16 if case == "sixteen" else 8
    labels = [f"f{i}" for i in range(width)]
    if case == "named-renamed":
        labels = ["start", "west", "low", "delta", "top", "east", "high", "base"]
    fields = ", ".join(f"{label}: I64" for label in labels)
    # Position the three live values in different slots without changing the
    # mathematical result. A worker passing them in read order must agree
    # with a constructor evaluated in physical field order.
    slots = {"named-reverse": (7, 3, 0), "named-mixed": (5, 1, 6)}.get(
        projection, (0, width // 2 - 1, width - 1))
    names = dict(zip(slots, ("x", "y", "z")))
    pattern = "Row " + " ".join(names.get(i, "_") for i in range(width))
    values = ["acc" if i % 2 else "n" for i in range(width)]
    if projection.startswith("named") or case == "computed":
        # Keep inactive slots distinct from n and n + 3 when those two move.
        offset = 11 if slots[0] != 0 else 0
        values = [f"(wrapping-add-i64 n {i + offset})" for i in range(width)]
    for slot, value in zip(slots, ("n", "(wrapping-add-i64 n 3)", "acc")):
        values[slot] = value
    if case == "argument":
        values[1] = "seen"
    record = "(Row " + " ".join(values) + ")"
    body = score("x", "y", "z")
    signature, params = "Row -> I64", "row"
    call = "consume " + record
    bridge = ""
    if case.endswith("manual"):
        signature, params = "I64 -> I64 -> I64 -> I64", "x y z"
        call = "consume n (wrapping-add-i64 n 3) acc"
    elif case == "parameter":
        params = f"({pattern})"
    elif projection.startswith("named"):
        x, y, z = (f"(row.{labels[i]})" for i in slots)
        body = score(x, y, z)
        if case == "named-repeat":
            body = (f"let weighted = wrapping-mul-i64 {x} 6 in\n"
                    f"  wrapping-sub-i64 (wrapping-add-i64 weighted (wrapping-add-i64 {y} {x})) "
                    f"(wrapping-mul-i64 {z} 2)")
        elif case == "named-hidden":
            signature, params = "Row -> I64 -> I64", "row n"
            body = f"if eq-i64 (bit-and-i64 n 1) 0 then {body} else n"
            call += " n"
        elif case == "named-conditional":
            body = f"if eq-i64 (bit-and-i64 {x} 1) 0 then {body} else {x}"
    elif case == "partial":
        signature, params = "Row -> I64 -> I64", "row n"
        body = f"if eq-i64 (bit-and-i64 n 1) 0 then\n    case row of\n      {pattern} -> {body}\n  else n"
        call += " n"
    else:
        if case == "effect":
            signature = "Row -> [IO] I64"
            body = f"do\n    _seen <- visit x (bit-and-i64 x 3)\n    {body}"
        body = f"case row of\n  {pattern} -> {body}"
    if case.startswith("bridge"):
        bridge, call = wrappers(case, record)
    bind = f"let value = {call} in"
    if case == "argument":
        bind = f"do\n    seen <- visit n (bit-and-i64 n 3)\n    let value = {call}"
    if case in ("effect", "bridge-effect"):
        bind = f"do\n    value <- {call}"
    io = case in EFFECTS
    template = (DATA / "argument-promotion.cinch.in").read_text()
    rendered = (template.replace("{{fields}}", fields).replace("{{type}}", signature)
                .replace("{{params}}", params).replace("{{body}}", body)
                .replace("{{bridge}}", bridge).replace("{{bind}}", bind)
                .replace("{{io}}", "[IO] " if io else "")
                .replace("{{run}}", "total <- loop count 0" if io else "let total = loop count 0"))
    if case == "bridge-unknown":
        return "import data/array as array\n" + rendered
    if case in ("renamed", "named-renamed"):
        return rendered.replace("consume", "evaluate").replace("Row", "Packet")
    return rendered


@cache
def checksum(count, partial, bridge):
    # Multiplication by 33 in loop and subtraction of twice the accumulator
    # in score leave an odd multiplier, so early errors survive long runs.
    acc = 0
    for n in range(count, 0, -1):
        if partial and n & 1:
            acc = 33 * acc + n
        else:
            acc = 31 * acc + 8 * n + 3 + bridge
        acc &= (1 << 64) - 1
    return acc


def validate(case, count, outputs):
    # Each forwarding wrapper adds one. The second consumer in bridge-double
    # returns the difference between n + 3 and n instead.
    extra = int(case.startswith("bridge")) + int(case in CHAINS)
    if case == "bridge-double":
        extra = 3
    total = checksum(count, case in CONDITIONAL or case == "bridge-branch", extra)
    return outputs == [total, count if case in EFFECTS else 0]


def metrics(ir):
    functions = dict(re.findall(r'^define [^\n@]*@"?([^"(]+)"?\([^\n]*\n(.*?)^}', ir, re.M | re.S))
    # Follow the hot path, excluding compatibility stubs and unused variants
    # of a promoted worker. Calls on this path pass only i64 operands.
    def calls(body, stem):
        return re.findall(rf'\bcall [^\n@]*@"?([^" (]*\.Main\.(?:{stem})[^" (]*)"?\(([^)]*)\)', body)

    def bodies_of(edges):
        return "\n".join(functions.get(name, "") for name, _ in edges)

    loop = "\n".join(body for name, body in functions.items() if ".Main.loop" in name)
    relays = calls(loop, "relay")
    relay = bodies_of(relays)
    bridges = calls(relay if relays else loop, "bridge")
    bridge = bodies_of(bridges)
    callees = calls(bridge if bridges else loop, "consume|evaluate")
    bodies = bodies_of(callees)
    helpers = calls(bridge, "keep|other|apply")
    return dict(consumer_calls=len(callees), targets=[name for name, _ in callees],
                arguments=sum(args.count("i64 ") for _, args in callees),
                relay_arities=[args.count("i64 ") for _, args in relays],
                bridge_arities=[args.count("i64 ") for _, args in bridges],
                helper_targets=[name for name, _ in helpers],
                indirect_calls=bodies_of(helpers).count("@__apply.1("),
                relay_loads=relay.count("load i64"),
                bridge_entry_loads=bridge.partition("br i1 ")[0].count("load i64"),
                consumer_loads=bodies.count("load i64"), bridge_loads=bridge.count("load i64"),
                consumer_branches=bodies.count("br i1 "), loop_stores=loop.count("store "),
                entry_loads=bodies.partition("br i1 ")[0].count("load i64"),
                ctor_calls=loop.count("@cinch.typed.alloc.ctor("),
                rc_calls=loop.count("@cinch.typed.rc."),
                visit_calls=len(re.findall(r'\bcall [^\n@]*@"?boolean_visit"?\(', ir)))


def machine_metrics(assembly):
    # Count instructions in the exported loop only. Private workers can be
    # anonymous labels after lowering, so their cost is in total text bytes.
    loop = re.search(r"^[0-9a-f]+ <_?cinch\.typed\.m\.Main\.loop>:\n(.*?)(?:\n\n|\Z)",
                     assembly, re.M | re.S)
    if not loop:
        return {}
    instructions = re.findall(
        r"^[ \t]*[0-9a-f]+:[ \t]+(?:(?:[0-9a-f]{2}|[0-9a-f]{8})[ \t]+)+([a-z][\w.]*)",
        loop[1], re.M)
    return dict(loop_instructions=len(instructions),
                loop_calls=sum(op.startswith("call") or op in ("bl", "blr") for op in instructions))


def verify(results, require_fold):
    for name, row in results.items():
        case = name.split("-", 1)[1]
        raw = row["raw"]
        if case.startswith("bridge"):
            if len(raw["bridge_arities"]) != 1 or len(raw["relay_arities"]) != int(case in CHAINS):
                raise RuntimeError(f"{name}: missing wrapper boundary, got {raw}")
        if case == "bridge-unknown":
            if raw["indirect_calls"] != 1 or raw["consumer_calls"]:
                raise RuntimeError(f"{name}: expected one indirect call, got {raw}")
        elif raw["consumer_calls"] != 1:
            raise RuntimeError(f"{name}: expected one noinline call in loop or bridge, got {raw}")
        if case in ("bridge-escape", "bridge-double") and len(raw["helper_targets"]) != 1:
            raise RuntimeError(f"{name}: missing independent whole-record use, got {raw}")
        if case in EFFECTS and not raw["visit_calls"]:
            raise RuntimeError(f"{name}: missing observable effect")
        strict = require_fold and name.startswith("candidate-")
        if strict and case in FORWARD:
            arities = raw["relay_arities"] + raw["bridge_arities"]
            if any(n != 3 for n in arities) or raw["relay_loads"] or raw["bridge_loads"]:
                raise RuntimeError(f"{name}: incomplete propagation across wrappers, got {raw}")
        if strict and case in BOXED:
            if raw["bridge_arities"] != [1] or not raw["ctor_calls"]:
                raise RuntimeError(f"{name}: unexpectedly promoted boxed wrapper, got {raw}")
            if case == "bridge-branch" and raw["bridge_entry_loads"] != 1:
                raise RuntimeError(f"{name}: branch-only payload loaded eagerly, got {raw}")
        if strict and case in CONDITIONAL:
            expected_args = 1 if case == "named-conditional" else 2
            expected_entry = 1 if case == "named-conditional" else 0
            if (raw["arguments"] != expected_args or raw["entry_loads"] != expected_entry
                    or raw["consumer_loads"] < 3):
                raise RuntimeError(f"{name}: unexpectedly promoted conditional reads, got {raw}")
        if case.endswith("manual") or (strict and case in POSITIVES):
            if raw["arguments"] != 3 or raw["consumer_loads"]:
                raise RuntimeError(f"{name}: expected three scalar arguments, got {raw}")
            if case != "bridge-manual":
                checks = row["allocation_checks"]
                if raw["ctor_calls"] or checks[257] != checks[0]:
                    raise RuntimeError(f"{name}: expected allocation-free loop, got {checks}")


if __name__ == "__main__":
    benchmark(description=__doc__, name="argument-promotion", cases=CASES, source=source,
              metrics=metrics, machine_metrics=machine_metrics, count_env="BOOLEAN_COUNT",
              driver=DATA / "boolean-dispatch.c", validate=validate, verify=verify,
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ())
