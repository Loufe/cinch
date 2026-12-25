#!/usr/bin/env python3
"""CT-210: audit manifest-pinned Stage 3 compiler units using LLVM hotcoldsplit."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import resource
import subprocess

SUBSET = ("cinch/ad", "cinch/core/syntax", "cinch/document", "cinch/parse/token", "cinch/report",
          "cinch/runtime-ir/expr", "cinch/runtime-ir/rc-decls", "cinch/type/syntax")
CONTROL = b"""declare void @panic() cold
define void @caller(i1 %v) {
entry:
 br i1 %v,label %rare,label %done, !prof !0
rare:
 call void @panic()
 call void @panic()
 call void @panic()
 call void @panic()
 call void @panic()
 br label %done
done:
 ret void
}
!0 = !{!"branch_weights", i32 1, i32 9999}
"""


def optimize(opt, data, passes):
    p = subprocess.run([opt, "-S", f"-passes={passes}", "-pass-remarks=hotcoldsplit",
                        "-o", "-", "-"], input=data, capture_output=True, timeout=180)
    if p.returncode:
        failure = p.stderr.decode().split("LLVM ERROR")[0].splitlines()
        reason = [line for line in failure if not line.startswith("remark:")]
        raise RuntimeError("\n".join(reason[:4])[:700] or "opt failed")
    return p.stdout, p.stderr.count(b" split cold code into ")


def functions(ir):
    groups = {k for k, body in re.findall(rb"(?m)^attributes #(\d+) = (.*)", ir)
              if b"cold" in body.split()}
    functions = {}
    for header in re.findall(rb"(?m)^define .*", ir):
        raw = re.search(rb'@("[^"]+"|[^ (]+)\(', header)[1].strip(b'"')
        name = re.sub(rb"\\([A-Fa-f0-9]{2})", lambda m: bytes([int(m[1], 16)]), raw)
        functions[name] = (b"cold" in header.split()
                           or any(x in groups for x in re.findall(rb" #(\d+)", header)))
    return functions


def compare(before, after, remarks):
    a, b = functions(before), functions(after)
    added = b.keys() - a.keys()
    if remarks != len(added) or a.keys() - b.keys() or not all(b[k] for k in added):
        raise ValueError(f"unexpected function delta: {remarks} splits, {len(added)} new")
    marked = [k for k in a if b[k] and not a[k]]
    counts = dict(definitions=len(a), already_cold=sum(a.values()), extracted=remarks,
                  newly_cold=len(marked), newly_cold_tail=sum(k.endswith(b"#tail") for k in marked))
    return counts, [s.decode() for s in sorted(added)]


def survey(ir):
    weights = {}
    for key, x, y in re.findall(rb'(?m)^!(\d+) = !\{!"branch_weights", i32 (\d+), i32 (\d+)\}', ir):
        weights[key] = (int(x), int(y))
    branches = re.findall(rb"(?m)^  br i1 .*", ir)
    targets = Counter()
    ratios = Counter()
    for line in branches:
        m = re.search(rb"label %([^,]+), label %([^,]+), !prof !(\d+)", line)
        if m:
            x, y = weights[m[3]]
            ratios[f"{x}:{y}"] += 1
            targets[re.sub(rb"\d+$", b"", m[1 if x < y else 2]).decode()] += 1
    calls = re.findall(rb"(?m)^  .*?\bcall\b .*?@([^ (]+)\(.*\) cold(?:,.*)?$", ir)
    counts = dict(conditional=len(branches), weighted=sum(targets.values()),
                  prof_uses=len(re.findall(rb"(?m)^(?:  |define ).* !prof ![0-9]+", ir)), entry_counts=ir.count(b'"function_entry_count"'),
                  summary=ir.count(b'"ProfileSummary"'), cold_direct_calls=len(calls),
                  unreachable=len(re.findall(rb"(?m)^  unreachable$", ir)))
    return counts, targets, ratios, Counter(x.decode() for x in calls)


def post_o2(opt, path, expected):
    ir = path.read_bytes()
    if hashlib.sha256(ir).hexdigest() != expected:
        raise ValueError(f"IR hash mismatch for {path}")
    before, _ = optimize(opt, ir, "default<O2>")
    try:
        after, remarks = optimize(opt, ir, "default<O2>,hotcoldsplit")
    except RuntimeError as err:
        return {"failure": str(err)}
    summary, helpers = compare(before, after, remarks)
    return dict(**summary, helpers=helpers)


def main():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stage", type=Path, default=Path("build/bootstrap/stage3"))
    parser.add_argument("--opt", default="opt")
    parser.add_argument("--o2", nargs="*", default=SUBSET, help="names for post-O2 comparison")
    parser.add_argument("--all-o2", action="store_true")
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    version = subprocess.check_output([args.opt, "--version"], text=True).splitlines()[0]
    control = compare(CONTROL, *optimize(args.opt, CONTROL, "hotcoldsplit"))
    if control[0]["extracted"] != 1:
        raise ValueError("positive control failed")
    manifest = (args.stage / "modules.json").read_bytes()
    modules = json.loads(manifest)["modules"]
    paths = {name: args.stage / "modules" / name.replace("/", "__") / "unit.ll" for name in modules}
    if (len(set(paths.values())) != len(paths)
            or set(paths.values()) != set(args.stage.glob("modules/*/unit.ll"))
            or not set(args.o2) <= paths.keys()):
        raise ValueError("manifest and module selection disagree")
    report = dict(llvm=version, manifest_sha256=hashlib.sha256(manifest).hexdigest(),
                  control=control, modules={}, o2={})
    totals, labels, weights, callees = Counter(), Counter(), Counter(), Counter()
    for name, path in sorted(paths.items()):
        ir = path.read_bytes()
        if hashlib.sha256(ir).hexdigest() != modules[name]["ir_sha256"]:
            raise ValueError(f"IR hash mismatch for {name}")
        counts, targets, ratios, calls = survey(ir)
        try:
            split, helpers = compare(ir, *optimize(args.opt, ir, "hotcoldsplit"))
        except RuntimeError as err:
            optimize(args.opt, ir, "verify")
            split, helpers = {"failed": 1}, []
            counts["definitions"] = len(functions(ir))
            counts["already_cold"] = sum(functions(ir).values())
            report.setdefault("failures", {})[name] = str(err)
        counts.update(split)
        totals.update(counts)
        labels.update(targets)
        weights.update(ratios)
        callees.update(calls)
        report["modules"][name] = dict(**counts, helpers=helpers)
    selection = sorted(paths) if args.all_o2 else args.o2
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = {name: pool.submit(post_o2, args.opt, paths[name], modules[name]["ir_sha256"])
                   for name in selection}
        for name, result in futures.items():
            report["o2"][name] = result.result()
    report.update(totals=totals, targets=labels, ratios=weights, callees=callees)
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
