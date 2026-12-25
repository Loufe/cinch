#!/usr/bin/env python3
"""CT-205: isolate callback forwarding across a separately linked LLVM broker.

Run independently of bench_callback_broker.py. Only the client is visible
to the passes under test. Each transformed client is then linked against its
real broker, so a wrong constant propagated by the optimizer fails at runtime.
"""
import argparse
import json
from pathlib import Path
import re

from callback_benchmark import CLANG, ROOT, run


def calibration(directory):
    # Withhold the implementation from opt. Only the forwarding broker promises
    # to pass argument 1 to callback 0 unchanged and uninspected. Compare
    # inspection without transformation, transformation, and absent metadata.
    directory.mkdir(exist_ok=True, parents=True)
    results = {}
    for kind, index in (("absent", None), ("forward", 1), ("inspected", -1), ("computed", -1)):
        annotation = "" if index is None else f"!callback !{{!{{i64 0, i64 {index}, i1 false}}}} "
        computed = kind == "computed"
        expected = 49 if computed else 42
        client = f"""declare {annotation}i64 @broker(ptr, i64)

define internal i64 @worker(i64 %x) {{
  %y = mul i64 %x, 7
  ret i64 %y
}}

define i32 @main() {{
  %y = call i64 @broker(ptr @worker, i64 6)
  %bad = icmp ne i64 %y, {expected}
  %result = zext i1 %bad to i32
  ret i32 %result
}}
"""
        adjust = "  %adjusted = add i64 %x, 1\n" if computed else ""
        operand = "%adjusted" if computed else "%x"
        finish = "ret i64 %y"
        if kind == "inspected":
            finish = ("%ok = icmp eq i64 %x, 6\n"
                      "  %checked = select i1 %ok, i64 %y, i64 0\n  ret i64 %checked")
        broker = f"""define i64 @broker(ptr %callback, i64 %x) {{
{adjust}  %y = call i64 %callback(i64 {operand})
  {finish}
}}
"""
        (directory / f"{kind}.ll").write_text(client)
        (directory / f"{kind}-broker.ll").write_text(broker)
        results[kind] = {}
        for pipeline in ("verify", "ipsccp", "default<O2>", "attributor"):
            target = f"{kind}-{'O2' if pipeline == 'default<O2>' else pipeline}.ll"
            run(directory, "opt", "-S", f"-passes={pipeline}", f"{kind}.ll", "-o", target)
            run(directory, CLANG, "-O0", target, f"{kind}-broker.ll", "-o", "check")
            run(directory, "./check")
            ir = (directory / target).read_text()
            worker = re.search(r"^define [^\n]*@worker\(.*?^}", ir, re.M | re.S)
            if not worker:
                raise RuntimeError(f"{target}: missing calibration worker")
            folded = f"ret i64 {expected}" in worker[0]
            if folded and kind != "forward":
                raise RuntimeError(f"{target}: constant propagated without forwarding")
            results[kind][pipeline] = dict(expected=expected, worker_folded=folded)
    print("Forwarding folded by", [p for p, r in results["forward"].items() if r["worker_folded"]])
    return dict(opt=run(directory, "opt", "--version").stdout.splitlines()[0],
                clang=run(directory, CLANG, "--version").stdout.splitlines()[0], passes=results)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, default=ROOT / "build/callback-calibration")
    args = parser.parse_args()
    report = calibration(args.work.resolve())
    (args.work / "report.json").write_text(json.dumps(report, indent=2) + "\n")
