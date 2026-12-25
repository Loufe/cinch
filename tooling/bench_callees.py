#!/usr/bin/env python3
"""CT-204: inspect residual indirect calls in separately emitted closure helpers.

--compare clang raises the called-value propagation limit to 32 at -O2.
--compare opt runs that pass before -O2 against a verify-only control.
Both modes require byte-identical emitted client IR in each pair. The report
records each indirect site and its metadata before and after Clang. A plain
run (optionally with --baseline) measures the compiler's own emission.
"""
from functools import cache
import json
import re
import sys

from callback_benchmark import DATA, benchmark, digest, run

# The pure sets exceed the current 12-arm devirtualization limit. Effectful
# calls retain dynamic dispatch even for a single target. Counts are local:
# the external provider has a separate helper unseen by the client.
WIDTHS = {"closed": 13, "renamed": 13, "full": 16, "opaque": 1, "edited": 1, "single": 1, "pair": 2}


def source(case):
    template = (DATA / "callees.cinch.in").read_text()
    prefix, rest = template.split("-- begin worker\n")
    worker, loop = rest.split("-- end worker\n")
    effect = case in ("single", "pair")
    names = [("route" if case == "renamed" else "arm") + str(i) for i in range(WIDTHS[case])]
    definitions = [worker.replace("{{name}}", name).replace("{{factor}}", str(i * 2 + 3))
                   for i, name in enumerate(names)]
    choice = names[-1]
    for i, name in reversed(list(enumerate(names[:-1]))):
        choice = f"if eq-i64 tag {i} then {name} else {choice}"
    mask = 1 if effect else 15
    selector = f"let tag = bit-and-i64 n {mask} in\n  {{{{invoke}}}} ({choice}) n"
    if case in ("opaque", "edited"):
        selector = """case supply n of
    (unknown, value) -> {{invoke}} (if eq-i64 (bit-and-i64 n 1) 0 then arm0 else unknown) value"""
    body = "wrapping-add-i64 (chosen n 7) n"
    if effect:
        body = "do\n  result <- chosen n 7\n  wrapping-add-i64 result n"
    return ((prefix + "\n".join(definitions) + loop)
            .replace("{{imports}}", "import fixture/provider (supply)" if case in ("opaque", "edited") else "")
            .replace("{{selector}}", selector)
            .replace("{{invoke}}", "dispatch" if case == "renamed" else "invoke")
            .replace("{{io}}", "[IO] " if effect else "")
            .replace("{{body}}", body)
            .replace("{{effect}}", "do\n  _seen <- visit x (bit-and-i64 x 3)\n  " if effect else "")
            .replace("{{bind}}", "do\n    value <- step n" if effect else "let value = step n in")
            .replace("{{run}}", "total <- loop count 0" if effect else "let total = loop count 0"))


def provider(case, scratch, compiler, interfaces, manifest):
    if case not in ("opaque", "edited"):
        return None
    src = scratch / "fixture/provider.cinch"
    src.parent.mkdir()
    template = (DATA / "callees-provider.cinch.in").read_text()
    src.write_text(template.replace("{{factor}}", "5" if case == "opaque" else "9"))
    run(scratch, compiler, "--emit-object", "--interfaces", interfaces, "--objects", manifest,
        "fixture/provider.cinch", "provider.ll", "provider.o", "provider.cpk")
    # Compile the client in a fresh compiler process with only the packaged
    # interface and object available. Even the edited client source is identical.
    src.unlink()
    obj, package = scratch / "provider.o", scratch / "provider.cpk"
    cfg = json.loads(manifest.read_text())
    cfg.update(object=str(obj), object_sha256=digest(obj),
               metadata=str(package), metadata_sha256=digest(package))
    path = scratch / "provider.json"
    path.write_text(json.dumps(cfg))
    return package, path


@cache
def expected(case, count):
    total = 0
    effect = case in ("single", "pair")
    for n in range(count, 0, -1):
        index = min(n & (1 if effect else 15), WIDTHS[case] - 1)
        factor = 2 * index + 3
        if case in ("opaque", "edited") and n & 1:
            factor = 5 if case == "opaque" else 9
        total = (33 * total + (factor + 1) * n + 7) % (1 << 64)
    return [total, count if effect else 0]


def metrics(ir):
    # Reconstruct the union from actual .app stubs, independently of LLVM's
    # value propagation. Never treat a closure's generic entry as a worker.
    workers, sites = {}, []
    nodes = dict(re.findall(r"^!(\d+) = !\{([^}]*)\}", ir, re.M))
    invoke_calls = 0
    for name, body in re.findall(r'^define [^\n@]*@"?([^"(]+)"?\([^\n]*\n(.*?)^}', ir, re.M | re.S):
        if name.endswith((".invoke", ".dispatch")):
            invoke_calls += body.count("@__apply.2(")
        if name.endswith(".app"):
            match = re.search(r'@"?(cinch\.typed\.#apply\.[^"(]+)"?\((?:[^,\n]+,){3}'
                              r' ptr (?:nonnull )?@"?([^", ]+)', body)
            if match:
                workers.setdefault(match[1], set()).add(match[2])
        for call in re.finditer(r'\bcall [^\n]*? ([%@]"?[^" (\n]+"?)\([^\n]*', body):
            metadata = re.search(r'!callees !(\d+)', call[0])
            if not metadata and call[1].startswith("@"):
                continue
            targets = sorted(re.findall(r'@"?([^",\s]+)', nodes[metadata[1]])) if metadata else None
            sites.append(dict(caller=name, operand=call[1], callees=targets))
    indirect = sum(site["operand"].startswith("%") for site in sites)
    return dict(invoke_calls=invoke_calls, indirect_calls=indirect, metadata=ir.count("!callees "),
                workers={k: sorted(v) for k, v in workers.items()}, sites=sites)


def verify(results, require_fold):
    for name, row in results.items():
        raw = row["raw"]
        case = name.split("-", 1)[1]
        workers = raw["workers"]
        local_sets = [group for group in workers.values() if any(".Main." in w for w in group)]
        if not raw["invoke_calls"] or len(local_sets) != 1 or len(local_sets[0]) != WIDTHS[case]:
            raise RuntimeError(f"{name}: expected residual binary application and local workers")
        indirect_helpers = {s["caller"] for s in raw["sites"] if s["operand"] == "%target"}
        if indirect_helpers != set(workers):
            raise RuntimeError(f"{name}: helper sites do not match emitted entry stubs")
        candidate = name.startswith("candidate-")
        if case == "edited":
            control = results[name.replace("-edited", "-opaque")]
            original = control["builds"][-1]["provider_object_sha256"]
            edited = row["builds"][-1]["provider_object_sha256"]
            if row["source_sha256"] != control["source_sha256"] or original == edited:
                raise RuntimeError(f"{name}: provider edit did not isolate a code change")

        for stage in ("raw", "optimized"):
            shape = row[stage]
            require_raw = stage == "raw" and (require_fold or "opt_flags" in row["backend"])
            require_optimized = stage == "optimized" and "clang_flags" in row["backend"]
            attached = 0
            for site in shape["sites"]:
                caller = site["caller"]
                if site["callees"] is not None:
                    attached += 1
                    # Clang may retain the original singleton metadata after
                    # replacing a worker pointer with a direct call.
                    operand = site["operand"]
                    direct = (stage == "optimized" and operand.startswith("@")
                              and site["callees"] == [operand[1:].strip('"')])
                    if (operand != "%target" and not direct) or site["callees"] != workers.get(caller):
                        raise RuntimeError(f"{name} {stage}: unexpected callee set {site}")
                elif candidate and (require_raw or require_optimized) and site["operand"] == "%target":
                    raise RuntimeError(f"{name}: missing callee set in {caller}")
            if attached != shape["metadata"] or (candidate and require_raw and attached != len(workers)):
                raise RuntimeError(f"{name} {stage}: unexpected metadata count")


BACKENDS = {
    "opt": dict(candidate=dict(opt_flags=["-passes=called-value-propagation",
                                          "--cvp-max-functions-per-value=32"]),
                baseline=dict(opt_flags=["-passes=verify"])),
    "clang": dict(candidate=dict(clang_flags=["-mllvm", "-cvp-max-functions-per-value=32"]),
                  baseline={}),
}


if __name__ == "__main__":
    benchmark(description=__doc__, name="callees", cases=WIDTHS, source=source,
              metrics=metrics, count_env="BOOLEAN_COUNT", driver=DATA / "boolean-dispatch.c",
              validate=lambda case, n, outputs: outputs == expected(case, n), verify=verify,
              link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else (),
              provider=provider, backend_pairs=BACKENDS)
