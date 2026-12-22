#!/usr/bin/env python3
"""Compare one direct handler's emitted LLVM transitions across local rewrites.

Requires well-formed 64-bit Cinch IR and unchanged callees and global objects.
Unknown instructions, cycles and incomplete frames fail closed. No IR executes.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path
import re


class Invalid(ValueError):
    """The transition is invalid or outside the checked subset."""


def require(condition, reason):
    if not condition:
        raise Invalid(reason)


def blocks(ir, symbol):
    header = rf'^define i64 @"?{re.escape(symbol)}"?\(i64 (%[\w.]+)\)[^\n]*\{{\n(.*?)^\}}'
    matches = re.findall(header, ir, re.M | re.S)
    require(len(matches) == 1, "expected one unary word entry")
    param, body = matches[0]
    graph = {}
    block = None
    for line in body.splitlines():
        # Profiling and alias metadata are outside the operational relation.
        line = line.partition(";")[0].partition(", !")[0].strip().replace('"', "")
        if line.endswith(":"):
            name = line[:-1]
            require(name not in graph, "duplicate block")
            block = graph[name] = []
        elif line:
            require(block is not None, "missing block label")
            block.append(line)
    return param, graph


@dataclass(frozen=True)
class Transition:
    result: object
    events: tuple
    allocated: int


class Execution:
    def __init__(self, param, status):
        self.status = status
        self.values = {param: "input"}
        self.stack = {}
        self.live = {}
        self.refs = {}
        self.visible = {}
        self.scopes = []
        self.events = []
        self.allocated = 0
        self.calls = 0
        self.pushes = 0
        self.finalized = False
        self.rehandled = False

    def value(self, operand):
        if re.fullmatch(r"-?\d+", operand):
            return int(operand) % (1 << 64)
        if operand.startswith("@"):
            return operand
        require(operand in self.values, f"unknown operand {operand}")
        val = self.values[operand]
        require(val is not None, "uninitialized value")
        return val

    def fields(self, pointer):
        # Pair objects by first exposure. A private allocate/drop pair can
        # shift physical identities without disturbing this correspondence.
        require(pointer in self.live, "dead or unknown frame")
        fields = self.live[pointer]
        require(None not in fields, "uninitialized field")
        key = self.visible.setdefault(pointer, len(self.visible))
        return key, tuple(fields), self.refs[pointer]

    def event(self, *args):
        # External operations synchronize both executions. Local stack and
        # control-flow steps may differ freely between those operations.
        scopes = tuple((label, self.fields(owner)) for _, label, owner in self.scopes)
        live = tuple(self.fields(owner) for owner in self.live)
        self.events.append((args, scopes, live))

    def release(self, pointer):
        require(pointer in self.live, "dead or unknown frame")
        if pointer in self.visible:
            self.event("release", self.fields(pointer))
        self.refs[pointer] -= 1
        if self.refs[pointer] == 0:
            require(None not in self.live[pointer], "drop of uninitialized fields")
            require(all(pointer != scope[2] for scope in self.scopes), "drop under live prompt")
            del self.live[pointer]

    def call(self, name, args, tail=False):
        # The seed allocates the same two immortal fields through a tuple
        # constructor and consumes a reference in each runtime wrapper.
        if name in {"cinch.typed.alloc.ctor.16", "Tuple.2@OO"}:
            fields = [None, None]
            if name == "Tuple.2@OO":
                require(len(args) == 2 and all(str(a).startswith("@") for a in args), "nonstatic field")
                fields = args
            else:
                require(args == [768], "unsupported layout")
            self.allocated += 16
            ptr = ("owner", self.allocated)
            self.live[ptr] = fields
            self.refs[ptr] = 1
            return ptr
        if name == "cinch.rc.dup.obj":
            require(len(args) == 1 and args[0] in self.live, "dup of dead frame")
            self.refs[args[0]] += 1
            return None
        if name in {"cinch.typed.rc.drop", "cinch.rc.drop.obj"} and args and isinstance(args[0], tuple):
            self.release(args[0])
            return None
        if name in {"cinch_ev_push", "cinch.runtime.evPush"}:
            require(len(args) == 4, "unsupported push")
            slot, label, owner, mask = args
            require(slot == "prompt" and mask == 0 and not self.pushes, "unsupported prompt")
            require(type(label) is int, "dynamic prompt label")
            self.pushes += 1
            self.scopes.append((slot, label, owner))
            if name == "cinch.runtime.evPush":
                self.release(owner)
            self.event("push", label)
            return "marker"
        if name in {"cinch_ev_pop", "cinch.runtime.evPop"}:
            require(self.scopes and args == [self.scopes[-1][0]], "unmatched pop")
            self.event("pop")
            self.scopes.pop()
            return "unit"
        if name in {"cinch.prim.neI64", "cinch.prim.eqI64"}:
            require(len(args) == 2 and all(type(x) is int for x in args), "symbolic comparison")
            return int((args[0] == args[1]) == (name == "cinch.prim.eqI64"))
        if name == "cinch.runtime.evIsYielding":
            require(args == [0], "unexpected wrapper arguments")
            return self.call("cinch_ev_is_yielding", [])
        if name == "cinch_ev_is_yielding":
            require(not args and self.calls == 1 and not self.rehandled, "unexpected status read")
            self.event("status")
            return self.status
        if name in {"cinch_ev_yield_rehandle", "cinch.runtime.evYieldRehandle"}:
            require(len(args) == 5, "unsupported rehandle")
            label, owner, dispatch, abort, capture = args
            require(self.status == 2 and not self.scopes and not self.rehandled, "bad rehandle")
            require(dispatch == "identity" and abort == capture == 0, "unsupported dispatch")
            self.rehandled = True
            require(type(label) is int, "dynamic rehandle label")
            self.event("rehandle", label, self.fields(owner), dispatch, abort, capture)
            if name == "cinch.runtime.evYieldRehandle":
                self.release(owner)
            return "unit"
        require(not any(isinstance(v, tuple) or v == "prompt" for v in args),
                "escaping frame")
        self.event(name, *args)
        if name in {"cinch_ev_id_closure", "cinch.runtime.evIdClosure"}:
            return "identity"
        if name in {"cinch.typed.rc.dup", "cinch.typed.rc.drop", "cinch.typed.rc.drop.leaf",
                    "cinch_ev_trace_index", "cinch.rc.drop.tobj"}:
            return "unit"
        require(not name.startswith(("cinch_ev_", "cinch.typed.alloc.", "cinch.typed.rc.")),
                "unsupported runtime operation")
        if self.calls and not self.scopes:
            require(tail and args == ["reply"] and not self.finalized, "unsupported finalizer")
            self.finalized = True
            return "finalized"
        self.calls += 1
        require(self.calls == 1 and self.scopes and args == ["input"], "expected one scoped body call")
        return "reply"

    def instruction(self, op, result, previous):
        if op in {"alloca [6 x i64]", "alloca [6 x i64], align 8"}:
            require("prompt" not in self.values.values(), "multiple prompts")
            return "prompt"
        if op == "alloca i64":
            self.stack[result] = None
            return result
        if m := re.fullmatch(r"ptrtoint ptr getelementptr inbounds \(i8, ptr (@[\w.$#]+), i64 8\) to i64", op):
            return m[1]
        if m := re.fullmatch(r"ptrtoint ptr getelementptr inbounds \(\[4 x i64\], ptr (@[\w.$]+), i64 0, i64 1\) to i64", op):
            return m[1]
        if m := re.fullmatch(r"ptrtoint ptr (%[\w.]+) to i64", op):
            ptr = self.value(m[1])
            require(ptr == "prompt" or ptr in self.live, "unknown cast")
            return ptr
        if m := re.fullmatch(r"getelementptr i64, ptr (%[\w.]+), i64 1", op):
            return ("field", self.value(m[1]))
        if m := re.fullmatch(r"store i64 (\S+), ptr (%[\w.]+)(?:, align 8)?", op):
            val, ptr = self.value(m[1]), self.value(m[2])
            if ptr in self.stack:
                self.stack[ptr] = val
            else:
                index = int(isinstance(ptr, tuple) and ptr[0] == "field")
                owner = ptr[1] if index else ptr
                require(owner in self.live and self.live[owner][index] is None, "bad field store")
                require(isinstance(val, str) and val.startswith("@"), "nonstatic field")
                self.live[owner][index] = val
            return None
        if m := re.fullmatch(r"load i64, ptr (%[\w.]+)", op):
            ptr = self.value(m[1])
            require(ptr in self.stack, "unknown load")
            return self.stack[ptr]
        if op.startswith("phi i64 "):
            incoming = [v for v, label in re.findall(r"\[ (\S+), %([\w.]+) \]", op) if label == previous]
            require(len(incoming) == 1, "ambiguous phi")
            return None if incoming[0] == "undef" else self.value(incoming[0])
        if m := re.fullmatch(r"icmp (eq|ne) i64 (\S+), (-?\d+)", op):
            left = self.value(m[2])
            require(type(left) is int, "symbolic branch")
            return (left == self.value(m[3])) == (m[1] == "eq")
        if m := re.fullmatch(r"(?:musttail )?call (?:i64|ptr|void) @([\w.$@]+)\((.*)\)", op):
            args = []
            for item in m[2].split(", ") if m[2] else []:
                arg = re.fullmatch(r"(?:i64|ptr|i32) (\S+)", item)
                require(arg, "unsupported call argument")
                args.append(self.value(arg[1]))
            return self.call(m[1], args, op.startswith("musttail "))
        raise Invalid(f"unsupported instruction {op}")

    def execute(self, graph):
        previous, label = None, "entry"
        seen = set()
        while label not in seen:
            seen.add(label)
            block = graph.get(label)
            require(block, f"missing block {label}")
            for line in block[:-1]:
                dest, _, op = line.rpartition(" = ")
                value = self.instruction(op, dest, previous)
                if dest:
                    self.values[dest] = value
            term = block[-1]
            previous = label
            if m := re.fullmatch(r"br label %([\w.]+)", term):
                label = m[1]
            elif m := re.fullmatch(r"br i1 (\S+), label %([\w.]+), label %([\w.]+)", term):
                cond = self.value(m[1])
                require(type(cond) is bool, "unsupported branch")
                label = m[2] if cond else m[3]
            elif m := re.fullmatch(r"ret i64 (\S+)", term):
                require(self.calls == 1 and not self.live and not self.scopes, "incomplete frame")
                result = self.value(m[1])
                require(result in ("reply", "input", "finalized") or type(result) is int, "escaping result")
                return Transition(result, tuple(self.events), self.allocated)
            else:
                raise Invalid(f"unsupported terminator {term}")
        raise Invalid("cyclic handler boundary")


def transitions(ir, symbol):
    param, graph = blocks(ir, symbol)
    return tuple(Execution(param, status).execute(graph) for status in (0, 1, 2))


def compare(source, residual, symbol):
    before, after = transitions(source, symbol), transitions(residual, symbol)
    for status, (a, b) in enumerate(zip(before, after)):
        require((a.result, a.events) == (b.result, b.events), f"semantic mismatch, status {status}")
    return tuple(b.allocated - a.allocated for a, b in zip(before, after))


def within_budget(costs):
    return max(costs) <= 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("symbol")
    parser.add_argument("source", type=Path)
    parser.add_argument("residual", type=Path)
    args = parser.parse_args()
    try:
        costs = compare(args.source.read_text(), args.residual.read_text(), args.symbol)
    except ValueError as error:
        raise SystemExit(f"transition rejected: {error}")
    print("related; payload byte deltas (normal, abort, capture)", costs)
    if not within_budget(costs):
        raise SystemExit("allocation budget exceeded")
