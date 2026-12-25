#!/usr/bin/env python3
"""CT-200. Compare recursive workers and independently replay their certificates.

Example: python3 tooling/bench_worker_proofs.py --stage build/bootstrap/stage3
  --baseline-compiler old/cinch --proof-runs 3 --tamper --require-fold
  --counts 10001 100003 1000001

Only the candidate must implement the proof CLI. Proof times include fresh
compiler startup and loading the source and interfaces. Native executions
use ordinary release IR, with no certificate instrumentation.
"""
import argparse
from contextlib import ExitStack
from copy import deepcopy
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

from callback_benchmark import DATA, benchmark, build, digest, run, sample
import worker_workload as corpus

FIELDS = {"nodes", "constructors", "tuples", "closures", "opaqueSites"}


def metrics(ir):
    names = re.findall(r'^define [^\n]*?@"cinch\.typed\.m\.Main\.([\w]+\$worker\d+)', ir, re.M)
    return dict(worker_names=sorted(set(names)), worker_definitions=len(names))


def validate_proof(case, data, names):
    if data["schema"] != 1 or not isinstance(data["workers"], list):
        raise RuntimeError(f"{case}: unknown proof schema")
    records = data["workers"]
    if bool(records) != (case in corpus.PIPELINES):
        raise RuntimeError(f"{case}: unexpected worker count {len(records)}")
    summaries = []
    for record in records:
        actual, limit = record["actual"], record["limit"]
        if (set(actual) != FIELDS or set(limit) != FIELDS or any(
                type(cost[k]) is not int or cost[k] < 0 for k in FIELDS for cost in (actual, limit))
                or any(actual[k] > limit[k] for k in FIELDS)):
            raise RuntimeError(f"{case}: malformed or excessive worker cost")
        if len(record["claims"]) != 8 or not record["trace"]:
            raise RuntimeError(f"{case}: incomplete proof")
        name = record["worker"].split(".")[-1]
        if name not in names:
            raise RuntimeError(f"{case}: certified {name} absent from ordinary release IR {names}")
        summaries.append({key: record[key] for key in ("worker", "source", "actual", "limit")})
    return summaries


def change_literal(node):
    """Change one dense Core integer, preserving its type, shape and cost."""
    if isinstance(node, dict):
        return any(change_literal(child) for child in node.values())
    if isinstance(node, list):
        if len(node) == 3 and node[0] == "int":
            node[2] = "2" if node[2] == "1" else "1"
            return True
        return any(change_literal(child) for child in node)
    return False


def corruptions(data):
    yield "omitted", dict(data, workers=data["workers"][1:])
    yield "duplicated", dict(data, workers=data["workers"] + data["workers"][:1])
    for key in ("limit", "actual"):
        altered = deepcopy(data)
        altered["workers"][0][key]["nodes"] += 1
        yield key, altered
    for key in ("worker", "trace"):
        altered = deepcopy(data)
        altered["workers"][0][key] += "X"
        yield key, altered
    altered = deepcopy(data)
    if not change_literal(altered["workers"][0]["claims"][2]["body"]):
        raise RuntimeError("expected a residual integer literal")
    yield "literal", altered
    # Keep both operands and the same type and application shape.
    altered = deepcopy(data)
    call = altered["workers"][0]["claims"][3]["body"]["clauses"][0]["body"]
    if call[0] == "apply" and call[2][0] == "apply" and call[3] != call[2][3]:
        call[3], call[2][3] = call[2][3], call[3]
        yield "argument-order", altered
    for index, name in ((3, "invocation"), (7, "inputs")):
        altered = deepcopy(data)
        claims = altered["workers"][0]["claims"]
        claims[index] = claims[0]
        yield name, altered


def test_corruptions(work, compiler, interfaces, data):
    text = (work / "Main.cinch").read_text()
    edited = text.replace("End -> acc", "End -> wrapping-add-i64 acc 1", 1)
    if edited == text:
        raise RuntimeError("expected an editable loop exit")
    rejected = []
    with tempfile.TemporaryDirectory(dir=work) as directory:
        root = Path(directory)
        src, proof = root / "Main.cinch", root / "proof.json"
        src.write_text(text)
        replay = [compiler, "--replay-worker-proofs", "--interfaces", interfaces, src.name, proof.name]
        # Check that moving the source and re-encoding JSON preserve a valid
        # certificate before attributing any rejection to an individual edit.
        def encode(value):
            return json.dumps(value, ensure_ascii=False, separators=(",", ":"))

        def reject(label, payload):
            proof.write_text(payload)
            for path in root.glob("*.diagnostics"):
                path.unlink()
            result = subprocess.run(replay, cwd=root, text=True, capture_output=True, timeout=180)
            notes = "".join(path.read_text() for path in root.glob("*.diagnostics"))
            if proof.read_text() != payload:
                raise RuntimeError(f"{label}: rejection overwrote the input certificate")
            if result.returncode <= 0 or "worker proof replay failed" not in notes:
                raise RuntimeError(f"{label}: expected replay failure, got {result.returncode} {notes}")
            rejected.append(label)

        proof.write_text(encode(data))
        run(root, *replay)
        for label, changed in corruptions(data):
            reject(label, encode(changed))
        reject("truncated", encode(data)[:-1])
        src.write_text(edited)
        reject("stale-source", encode(data))
    return rejected


def audit(work, case, row, compiler, interfaces, repeats, tamper):
    proof = work / "proof.json"
    emits, replays = [], []
    expected = None
    for _ in range(repeats):
        proof.unlink(missing_ok=True)
        for mode, times in (("emit", emits), ("replay", replays)):
            start = time.perf_counter_ns()
            run(work, compiler, f"--{mode}-worker-proofs", "--interfaces", interfaces,
                "Main.cinch", proof.name)
            times.append(time.perf_counter_ns() - start)
            if expected is None:
                expected = digest(proof)
            if digest(proof) != expected:
                raise RuntimeError(f"{case}: certificate changed during {mode}")
    data = json.loads(proof.read_bytes())
    summary = validate_proof(case, data, row["raw"]["worker_names"])
    row["proof"] = dict(sha256=expected, bytes=proof.stat().st_size, workers=summary,
                        interfaces_sha256=digest(interfaces), emit_ns=emits, replay_ns=replays)
    if tamper:
        row["proof"]["rejections"] = test_corruptions(work, compiler, interfaces, data)


def verify(results, require_fold):
    for key, row in results.items():
        side, case = key.split("-", 1)
        if any(b["emitted_sha256"] != row["raw"]["sha256"] for b in row["builds"]):
            raise RuntimeError(f"{key}: ordinary release IR changed between builds")
        if require_fold and side == "candidate":
            found = bool(row["raw"]["worker_names"])
            if found != (case != "manual"):
                raise RuntimeError(f"{key}: unexpected release worker inventory")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", choices=corpus.CASES)
    parser.add_argument("--proof-runs", type=int, default=2, help="0 for native comparisons only")
    parser.add_argument("--tamper", action="store_true", help="mutate the first pipeline certificate")
    parser.set_defaults(shuffle_seed=200)
    flags = ("-Wl,--gc-sections", "-Wl,-s") if sys.platform.startswith("linux") else ()
    with ExitStack() as stack:
        provider = corpus.packages(stack)
        config = None
        target = None

        def configure(args):
            nonlocal config, target
            config = args
            if args.proof_runs < 0:
                parser.error("--proof-runs must be nonnegative")
            if args.tamper:
                target = next((c for c in args.case or corpus.CASES if c in corpus.PIPELINES), None)
                if not target or not args.proof_runs:
                    parser.error("--tamper needs a pipeline case and at least one proof run")
            return build

        def extra_checks(work, case, row):
            if case == "imported":
                row["provider_sha256"] = digest(DATA / "worker-provider.cinch")
            row["boundaries"] = {n: sample(work, n, case, True, corpus.COUNT, corpus.validate)
                                 for n in (3, 4, 5, 6, 9, 41, 4097)}
            if not config.proof_runs or not work.name.startswith("candidate-"):
                return
            stage = config.stage.resolve()
            compiler = config.compiler.resolve() if config.compiler else stage / "cinch"
            interfaces = stage / "base.cpk"
            package = provider(case, work, compiler, interfaces, stage / "base-objects.json")
            audit(work, case, row, compiler, package[0] if package else interfaces,
                  config.proof_runs, case == target)

        benchmark(description=__doc__, name="worker-proofs", cases=corpus.CASES,
                  source=corpus.source, metrics=metrics, count_env=corpus.COUNT, driver=corpus.DRIVER,
                  validate=corpus.validate, verify=verify, link_flags=flags, provider=provider,
                  extra_checks=extra_checks, builder_factory=configure, parser=parser)


if __name__ == "__main__":
    main()
