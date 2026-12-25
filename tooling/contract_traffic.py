"""Count client payload loads and actual uniqueness decisions in an untimed build."""
import json
import os
from pathlib import Path
import re
import sys
import tempfile

from callback_benchmark import CLANG, DATA, run


def instrument(ir):
    # Follow the metadata graph instead of assuming a particular tag number.
    field = re.search(r'^!(\d+) = !\{!"cinch.field",', ir, re.M)
    if not field:
        raise ValueError("missing Cinch field type")
    tag = re.search(rf'^!(\d+) = !\{{!{field[1]}, !{field[1]}, i64 0\}}', ir, re.M)
    if not tag:
        raise ValueError("missing Cinch field access tag")
    load = re.compile(rf' = load i64, ptr .*?!tbaa !{tag[1]}\b')
    unique = re.compile(r'^  (%[-.$\w]+) = call i1 @cinch\.typed\.rc\.unique\(')
    output = []
    sites = 0
    client = False
    for line in ir.splitlines():
        if line.startswith("define "):
            client = ".Main." in line
        if client and load.search(line):
            sites += 1
            output.append("  call void @contract_field_read()")
        output.append(line)
        if client and (match := unique.match(line)):
            flag = match[1]
            output.append(f"  {flag}.probe = zext i1 {flag} to i32")
            output.append(f"  call void @contract_reuse(i32 {flag}.probe)")
        if line == "}":
            client = False
    if not sites:
        raise ValueError("no field reads found in client")
    output.extend(["declare void @contract_field_read()", "declare void @contract_reuse(i32)", ""])
    return "\n".join(output)


def replay(work, stage, flags, probes, corpus, case, environment):
    cfg = json.loads((stage / "base-objects.json").read_text())
    provider = work.parent / (work.name.split("-", 1)[0] + "-provider") / "provider.o"
    libs = ["-ldl", "-lpthread", "-lm"] if sys.platform.startswith("linux") else []
    with tempfile.TemporaryDirectory(dir=work) as directory:
        replay_dir = Path(directory)
        (replay_dir / "client.ll").write_text(instrument((work / "bench.ll").read_text()))
        run(replay_dir, CLANG, "-O2", "client.ll", DATA / "contract-traffic.c",
            work.parent / "driver.o", provider, cfg["object"], cfg["runtime_archive"], *libs, *flags, "-o", "bench")
        for probe in probes:
            n, chunk, stop, select = (probe[k] for k in ("count", "chunk", "stop", "select"))
            env = dict(os.environ, CINCH_LEAK_CHECK="1", CINCH_RC_DEBUG="0")
            env.update(environment(chunk, stop, select))
            env[corpus.COUNT] = str(n)
            proc = run(replay_dir, "./bench", env=env)
            elapsed, *outputs = map(int, proc.stdout.split())
            stats = re.search(r"contract-traffic: (\d+) (\d+) (\d+)", proc.stderr)
            if (not stats or "leaked=0" not in proc.stderr or elapsed < 0 or
                    not corpus.validate(case, n, outputs, stop=stop, chunk=chunk, select=select)):
                raise RuntimeError(f"{case} replay failed at {probe}: {proc.stdout} {proc.stderr}")
            probe.update(zip(("field_reads", "unique", "shared"), map(int, stats.groups())))
