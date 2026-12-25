"""Shared Stage 3 callback build, IR inspection and paired timing protocol."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import re
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "tooling/data"
CLANG = os.environ.get("CINCH_CLANG", "clang")


def run(work, *command, env=None):
    proc = subprocess.run(command, cwd=work, text=True, capture_output=True,
                          env=env, timeout=180)
    if proc.returncode:
        notes = "".join(p.read_text() for p in work.glob("*.diagnostics"))
        raise RuntimeError(f"{command}: exit {proc.returncode}\n{proc.stdout}{proc.stderr}{notes}")
    return proc


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def shape(path, metrics):
    # Stage 3 quotes foreign names as LLVM hex escapes, Clang prints ASCII.
    ir = re.sub(r"\\([0-9A-Fa-f]{2})", lambda m: chr(int(m[1], 16)), path.read_text())
    return dict(bytes=path.stat().st_size, sha256=digest(path),
                **metrics(ir),
                branches=ir.count("br i1 "), definitions=len(re.findall("^define ", ir, re.M)))


def build(work, stage, compiler, link_flags, *, case=None, provider=None, opt_flags=(), clang_flags=()):
    manifest = stage / "base-objects.json"
    interfaces = stage / "base.cpk"
    libs = ["-ldl", "-lpthread", "-lm"] if sys.platform.startswith("linux") else []
    # Discard interface packages and provider copies after linking. Keep only
    # the client source, IR, object and executable in the benchmark output.
    with tempfile.TemporaryDirectory(dir=work) as directory:
        scratch = Path(directory)
        (scratch / "Main.cinch").write_bytes((work / "Main.cinch").read_bytes())
        start = time.perf_counter_ns()
        package = provider(case, scratch, compiler, interfaces, manifest) if provider else None
        if package:
            interfaces, manifest = package
        cfg = json.loads(manifest.read_text())
        provider_ns = time.perf_counter_ns() - start if package else 0
        mode = "--emit-ir-only" if provider else "--emit-ir"
        run(scratch, compiler, mode, "--release", "--interfaces", interfaces,
            "--objects", manifest, "Main.cinch", "bench.ll")
        emitted = time.perf_counter_ns()
        (scratch / "bench.ll").replace(work / "bench.ll")
        if opt_flags:
            (work / "bench.ll").replace(work / "emitted.ll")
            run(work, "opt", "-S", *opt_flags, "emitted.ll", "-o", "bench.ll")
        optimized = time.perf_counter_ns()
        run(work, CLANG, "-O2", *clang_flags, "-c", "bench.ll", "-o", "bench.o")
        run(work, CLANG, "bench.o", "../driver.o", cfg["object"], cfg["runtime_archive"],
            *libs, *link_flags, "-o", "bench")
        return dict(emit_ns=emitted - start - provider_ns, provider_ns=provider_ns,
                    provider_object_sha256=cfg["object_sha256"] if package else None,
                    opt_ns=optimized - emitted if opt_flags else 0,
                    build_ns=time.perf_counter_ns() - start,
                    emitted_sha256=digest(work / ("emitted.ll" if opt_flags else "bench.ll")))


def text_bytes(work):
    size = run(work, "llvm-size", "-A", "bench.o").stdout
    sections = re.findall(r"^\s*(?:\.text(?:\.\S+)?|__text)\s+(\d+)", size, re.M)
    if not sections:
        raise RuntimeError(f"unrecognized text section in {size}")
    return sum(map(int, sections))


def inspect(work, metrics, clang_flags=()):
    run(work, CLANG, "-O2", *clang_flags, "-S", "-emit-llvm", "bench.ll", "-o", "optimized.ll")
    asm = run(work, "llvm-objdump", "-d", "bench.o").stdout
    (work / "bench.asm").write_text(asm)
    return dict(raw=shape(work / "bench.ll", metrics), optimized=shape(work / "optimized.ll", metrics),
                assembly_sha256=digest(work / "bench.asm"),
                object_sha256=digest(work / "bench.o"), binary_sha256=digest(work / "bench"),
                object_text_bytes=text_bytes(work), binary_bytes=(work / "bench").stat().st_size)


def sample(work, count, case, check, count_env, validate, *, extra_env=None):
    env = dict(os.environ, CINCH_RC_DEBUG="0", CINCH_ALLOC_STATS=str(int(check)),
               CINCH_LEAK_CHECK=str(int(check)))
    if extra_env:
        env.update(extra_env)
    env[count_env] = str(count)
    # Keep argv[0] identical across runs so startup allocation bytes compare.
    proc = run(work, "./bench", env=env)
    ns, *outputs = map(int, proc.stdout.split())
    if ns < 0 or not validate(case, count, outputs):
        raise RuntimeError(f"{work} n={count} wrong checksum or effects: {proc.stdout}")
    if check:
        stats = re.search(r"cinch-alloc: .*", proc.stderr)
        if "leaked=0" not in proc.stderr or not stats:
            raise RuntimeError(f"{work} failed leak/allocation check: {proc.stderr}")
        return stats[0]
    return ns


def rotated(jobs, index):
    offset = index % len(jobs)
    return jobs[offset:] + jobs[:offset]


def metrics_summary(raw):
    return {k: v for k, v in raw.items() if not isinstance(v, (list, dict))
            and k not in ("bytes", "sha256", "branches", "definitions")}


def benchmark(*, description, name, cases, source, metrics, count_env, validate, verify,
              link_flags=(), driver=None, provider=None, backend_pairs=None, machine_metrics=None,
              builder_factory=None, parser=None, extra_checks=None):
    if parser is None:
        parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--stage", type=Path, default=ROOT / "build/bootstrap/stage3")
    parser.add_argument("--compiler", type=Path)
    compare = parser.add_mutually_exclusive_group()
    compare.add_argument("--baseline", type=Path)
    compare.add_argument("--baseline-compiler", type=Path, help="compare another compiler using the same stage artifacts")
    if backend_pairs:
        compare.add_argument("--compare", choices=backend_pairs,
                             help="compare two backends using the same Stage 3 compiler")
    parser.add_argument("--work", type=Path, default=ROOT / "build" / name)
    parser.add_argument("--builds", type=int, default=3)
    parser.add_argument("--samples", type=int, default=9)
    parser.add_argument("--counts", type=int, nargs="+", default=[100_001, 5_000_000])
    parser.add_argument("--shuffle-seed", type=int,
                        help="randomize each sampling round with this reproducible seed")
    parser.add_argument("--require-fold", action="store_true",
                        help="require the expected candidate optimization in emitted IR")
    args = parser.parse_args()
    builder = builder_factory(args) if builder_factory else build
    if getattr(args, "case", None):
        cases = tuple(dict.fromkeys(args.case))
    if min(args.builds, args.samples, *args.counts) < 1 or max(args.counts) > 2**61:
        parser.error("builds, samples and counts must be positive, counts at most 2^61")
    if len(set(args.counts)) != len(args.counts):
        parser.error("counts must be distinct to keep samples independent")
    out = args.work.resolve()
    out.mkdir(parents=True, exist_ok=True)
    driver = driver or DATA / f"{name}.c"
    run(out, CLANG, "-O2", "-c", driver, "-o", "driver.o")
    report = dict(platform=platform.platform(), clang=run(out, CLANG, "--version").stdout.splitlines()[0],
                  driver_sha256=digest(driver), link_flags=link_flags, results={})
    stages = {"candidate": (args.stage, args.compiler or args.stage / "cinch")}
    if args.baseline:
        stages["baseline"] = (args.baseline, args.baseline / "cinch")
    elif args.baseline_compiler:
        stages["baseline"] = (args.stage, args.baseline_compiler)
    pair = {}
    if backend_pairs and args.compare:
        stages["baseline"] = stages["candidate"]
        pair = backend_pairs[args.compare]
        report["comparison"] = args.compare
        if any(config.get("opt_flags") for config in pair.values()):
            report["opt"] = run(out, "opt", "--version").stdout.splitlines()[0]
    jobs = []
    for label, (stage, compiler) in stages.items():
        identity = dict(compiler_sha256=digest(compiler), objects_sha256=digest(stage / "base-objects.json"))
        for case in cases:
            key = f"{label}-{case}"
            work = out / key
            work.mkdir(exist_ok=True)
            (work / "Main.cinch").write_text(source(case))
            row = dict(**identity, backend=pair.get(label, {}), source_sha256=digest(work / "Main.cinch"),
                       builds=[], samples={})
            report["results"][key] = row
            jobs.append((work, stage.resolve(), compiler.resolve(), case, row))

    if "baseline" in stages:
        for case in cases:
            rows = report["results"]
            if rows[f"candidate-{case}"]["source_sha256"] != rows[f"baseline-{case}"]["source_sha256"]:
                raise RuntimeError(f"{case}: different sources in paired benchmark")

    for i in range(args.builds):
        for work, stage, compiler, case, row in rotated(jobs, i):
            row["builds"].append(builder(work, stage, compiler, link_flags, case=case,
                                         provider=provider, **row["backend"]))
    if pair:
        for case in cases:
            hashes = {b["emitted_sha256"] for label in pair
                      for b in report["results"][f"{label}-{case}"]["builds"]}
            if len(hashes) != 1:
                raise RuntimeError(f"{case}: backends compared different emitted IR")
    for work, _, _, case, row in jobs:
        # Layered builds can choose flags only after validating the emitted
        # module and provider. Inspect the same pipeline as the final object.
        flags = row["builds"][-1].get("clang_flags", row["backend"].get("clang_flags", ()))
        row.update(inspect(work, metrics, flags))
        if machine_metrics:
            row["machine"] = machine_metrics((work / "bench.asm").read_text())
        row["median_build_ms"] = statistics.median(b["build_ns"] for b in row["builds"]) / 1e6
        row["allocation_checks"] = {n: sample(work, n, case, True, count_env, validate) for n in (0, 1, 2, 257)}
        if extra_checks:
            extra_checks(work, case, row)
        print(work.name, metrics_summary(row["raw"]), row["object_text_bytes"],
              "text bytes,", round(row["median_build_ms"], 2), "ms", flush=True)

    report["shuffle_seed"] = args.shuffle_seed
    rng = random.Random(args.shuffle_seed) if args.shuffle_seed is not None else None
    for n in args.counts:
        order = list(jobs)
        for i in range(-2 if rng else -1, args.samples):
            if rng:
                rng.shuffle(order)
            else:
                order = rotated(jobs, i)
            for work, _, _, case, row in order:
                ns = sample(work, n, case, False, count_env, validate)
                if i >= 0:
                    row["samples"].setdefault(n, []).append(ns)
        for work, _, _, _, row in jobs:
            median = statistics.median(row["samples"][n]) / n
            row.setdefault("median_ns_per_callback", {})[n] = median
            row.setdefault("mad_ns_per_callback", {})[n] = statistics.median(
                abs(t / n - median) for t in row["samples"][n])
            print(work.name, n, f"{median:.3f} ns/callback", flush=True)
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")

    verify(report["results"], args.require_fold)
