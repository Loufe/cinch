#!/usr/bin/env python3
"""CT-205: validate native callback brokers against the actual worker ABI.

Pass --baseline DIR to compare two Stage 3 compilers on the CT-204 corpus.
--require-fold checks candidate callback coverage. Inspect stale_callbacks
after optimization: LLVM can remove a target argument without stripping its
metadata. Run calibrate_callback_broker.py separately to test the effect
of genuine argument forwarding across a separately linked call boundary.
"""
import hashlib
import re
import sys

import bench_callees as corpus
from callback_benchmark import DATA, benchmark


def callback_list(header, nodes):
    # Raw Cinch attachments are inline. Clang interns both the outer singleton
    # list and its argument mapping, so resolve both levels independently.
    if "!callback " not in header:
        return None
    outer = header.split("!callback ", 1)[1]
    ref = re.match(r"!\d+", outer)
    if ref:
        outer = nodes[ref[0]]
    descriptor = re.match(r"!\{(!\d+|!\{[^}]*\})\}", outer)
    if not descriptor:
        raise RuntimeError(f"expected a singleton callback descriptor: {outer}")
    inner = nodes.get(descriptor[1], descriptor[1])
    if not re.fullmatch(r"!\{(?:i64 -?\d+, )+i1 false\}", inner):
        raise RuntimeError(f"invalid nonvariadic callback descriptor: {inner}")
    return [int(i) for i in re.findall(r"i64 (-?\d+)", inner)]


def metrics(ir):
    base = corpus.metrics(ir)
    nodes = dict(re.findall(r"^(!\d+) = (.*)$", ir, re.M))
    definitions = re.findall(r'^(define [^\n@]*@"?([^"(]+)"?\(([^\n)]*)\)[^\n]*)\n(.*?)^}', ir, re.M | re.S)
    # These workloads have scalar worker arguments. Count formal arguments
    # separately from call operands and independently from the shape name.
    arities = {name: len(args.split(", ")) if args else 0 for _, name, args, _ in definitions}
    helpers = {}
    stale = []
    for header, name, args, body in definitions:
        mapping = callback_list(header, nodes)
        if not name.startswith("cinch.typed.#apply."):
            if mapping is not None:
                raise RuntimeError(f"unexpected broker on non-helper: {header}")
            continue
        formals = args.split(", ")
        target = len(formals) > 3 and formals[3].startswith("ptr ") and formals[3].endswith(" %target")
        calls = re.findall(r"\bcall [^\n]*?%target\(([^)]*)\)", body)
        workers = base["workers"].get(name, [])
        if not calls:
            # An optimizer may specialize the indirect call. Distinguish that
            # from an attachment pointing outside the new function signature.
            if mapping is not None and (not target or mapping[0] != 3):
                stale.append(name)
            helpers[name] = dict(mapping=mapping, specialized=True, formals=len(formals))
            continue
        if len(calls) != 1 or not target:
            raise RuntimeError(f"{name}: expected formal 3 to be the single indirect callee")
        operands = calls[0].split(", ") if calls[0] else []
        if not workers or any(arities.get(w) != len(operands) for w in workers):
            raise RuntimeError(f"{name}: call and worker signatures differ: {operands}, {workers}")
        expected = [3] + [-1] * len(operands)
        if mapping is not None and mapping != expected:
            raise RuntimeError(f"{name}: expected {expected}, found {mapping}")
        helpers[name] = dict(mapping=mapping, specialized=False, formals=len(formals),
                             worker_arity=len(operands))
    count = sum(h["mapping"] is not None for h in helpers.values())
    if count != ir.count("!callback "):
        raise RuntimeError("unaccounted callback metadata outside a native broker")
    # Ignore LLVM's metadata renumbering to isolate executable IR changes.
    instructions = re.sub(r",? ![\w.]+ !\d+", "", "\n".join(d[3] for d in definitions))
    return dict(**base, callback_count=count, brokers=helpers, stale_callbacks=stale,
                stale_count=len(stale), instructions_sha256=hashlib.sha256(instructions.encode()).hexdigest())


def verify(results, require_fold):
    # Retain the indirect-site, callee-set, and source-removed provider checks.
    corpus.verify(results, False)
    for name, row in results.items():
        raw = row["raw"]
        if set(raw["workers"]) != set(raw["brokers"]) or raw["stale_count"]:
            raise RuntimeError(f"{name}: invalid emitted broker signatures")
        if not any(site["caller"] == "__apply.2" and site["operand"] == "%function"
                   for site in raw["sites"]):
            raise RuntimeError(f"{name}: missing open closure control")
        optimized = row["optimized"]
        for helper, info in optimized["brokers"].items():
            if info["mapping"] is not None and info["mapping"] != raw["brokers"][helper]["mapping"]:
                raise RuntimeError(f"{name}: optimizer changed callback mapping on {helper}")
        stale = optimized["stale_callbacks"]
        if stale:
            print(name, "stale optimized !callback", stale, flush=True)
        if require_fold and name.startswith("candidate-"):
            if raw["callback_count"] != len(raw["brokers"]) or stale:
                raise RuntimeError(f"{name}: missing or stale broker metadata")


if __name__ == "__main__":
    benchmark(description=__doc__, name="callback-broker", cases=corpus.WIDTHS,
              source=corpus.source, metrics=metrics, count_env="BOOLEAN_COUNT",
              driver=DATA / "boolean-dispatch.c", provider=corpus.provider,
              validate=lambda case, n, outputs: outputs == corpus.expected(case, n),
              verify=verify,
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else ())
