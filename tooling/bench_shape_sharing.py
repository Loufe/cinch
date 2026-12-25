#!/usr/bin/env python3
"""CT-207/208. Check worker sharing across a separately compiled import.

Run after a bootstrap with the matching rustc. Set CINCH_BOOTSTRAP_RLIB to
libcinch_bootstrap.rlib when the release build lives in another checkout.
Example invocation for paired client compilation and shuffled samples

    python3 tooling/bench_shape_sharing.py --stage build/bootstrap/stage3 \
        --baseline build/old/stage3 --counts 10001 100001 --shuffle-seed 208

Build times exclude provider construction. Use --fresh-client to include
compiler start and shutdown in every client build. One callback means
one dispatch through step. Manual controls fix only the phantom type, leaving
all runtime inputs unchanged. Nominal uses equal-layout records as live types.
Mixed varies a phantom argument while live varies both it and the payload.
Dictionary selects different arithmetic even for identical record layouts.
Family defines a recursive client function over a closed type family and
checks the boxed alternate still drops an unused input. The client owns the
family because Stage 3 currently rejects provider layers exporting it.
Heavy crosses LLVM's inlining threshold with a dependent chain of operations.
"""
import argparse
from contextlib import ExitStack
from functools import lru_cache
import json
import os
from pathlib import Path
import re
import select
import subprocess
import sys
import tempfile
import time

from callback_benchmark import CLANG, DATA, ROOT, benchmark, digest, run

FAMILIES = ("family", "family-manual", "family-live")
CASES = ("manual", "phantom", "renamed", "mixed", "nominal", "dictionary", "live",
         "heavy", "heavy-manual", *FAMILIES)
ROUNDS = 48


def provider_source():
    operations = [f"let x{i+1} = bit-xor-i64 (wrapping-mul-i64 x{i} 33) {7*i+11} in"
                  for i in range(ROUNDS)]
    return (DATA / "shape-provider.cinch.in").read_text().replace(
        "{{rounds}}", "\n  ".join(operations + [f"x{ROUNDS}"]))


def source(case):
    tags = ("Int", "Bool", "String", "Nat")
    declarations = ""
    if case in FAMILIES:
        tags = ("Amber", "Blue", "Red", "Sage")
        declarations = (DATA / "shape-family.cinch").read_text()
    if case == "renamed":
        tags = ("String", "Nat", "Int", "Bool")
    if case == "live":
        declarations = "data Ticket = { word: I64 }\n"
    if case == "nominal":
        tags = ("Zinc", "Argon", "Lead", "Copper")
        declarations = "".join(f"data {t} = {{ word: I64 }}\n" for t in tags)
    if case == "dictionary":
        declarations = "".join(
            f"instance Score {t}\n  score t = wrapping-add-i64 t.value {i * 13 + 1}\n"
            for i, t in enumerate(tags))
    template = (DATA / "shape-sharing.cinch.in").read_text()
    for i, t in enumerate(tags):
        value = f"(wrapping-add-i64 n {i * 7})"
        if case in FAMILIES:
            # Choose both swap parities at every tag. The return value and
            # discarded argument depend on a bit independent of the dispatch.
            rounds = "(if eq-i64 (bit-and-i64 n 4) 0 then 3 else 4)"
            if case == "family-live" and i == 3:
                call = f"(convert @Other {rounds} (Pass {value}) (Pass n)).word"
            else:
                call = f"convert @{'Amber' if case == 'family-manual' else t} {rounds} {value} n"
        elif case.startswith("heavy"):
            call = f"scramble @{'Int' if case == 'heavy-manual' else t} (Token {value})"
        elif case == "dictionary":
            call = f"evaluate @{t} (Token {value})"
        elif case == "nominal":
            call = f"(retain @{t} ({t} {value})).word"
        elif case == "live" and i & 1:
            call = f"(unpack @{t} @Ticket (Parcel (Ticket {value}))).word"
        elif case in ("mixed", "live"):
            call = f"unpack @{t} @I64 (Parcel {value})"
        else:
            call = f"project @{'Int' if case == 'manual' else t} (Token {value})"
        template = template.replace("{{%d}}" % i, call)
    if case == "renamed":
        template = template.replace("step", "dispatch")
    return template.replace("{{declarations}}", declarations)


@lru_cache(None)
def checksum(kind, count):
    mask = (1 << 64) - 1
    total = 0
    for n in range(count, 0, -1):
        value = n + (n & 3) * 7
        if kind == "dictionary":
            value += 13 * (n & 3) + 1
        elif kind == "family":
            value = value if n & 4 else n
        elif kind == "heavy":
            for i in range(ROUNDS):
                value = ((value * 33) ^ (7 * i + 11)) & mask
        total = (total * 33 + value) & mask
    return total


def validate(case, count, outputs):
    kind = case.split("-", 1)[0]
    if kind not in ("dictionary", "heavy", "family"):
        kind = "plain"
    return outputs == [checksum(kind, count), 0]


FAMILY = r'cinch\.typed\.m\.Main\.convert\$fl_\d+'
WORKER = r'cinch\.typed\.i\.fixture\$2fprovider\$2e\w+\.r\d+'


def metrics(ir):
    bodies = re.findall(r'^define [^\n]*?@"?(' + WORKER + r')"?\([^\n]*\{\n(.*?)^\}', ir, re.S | re.M)
    # Family workers are public forwarders to private tail loops. Compare
    # their implementations, ignoring only references to their own symbols.
    family = re.findall(r'^define [^\n]*?@"?(' + FAMILY + r'(?:#tail)?)"?\([^\n]*\{\n(.*?)^\}',
                        ir, re.S | re.M)
    loops = dict(family)
    for name, body in family:
        if not name.endswith("#tail"):
            bodies.append((name, loops.get(name + "#tail", body).replace(name, "self")))
    return dict(workers=len(bodies), unique_bodies=len({body for _, body in bodies}),
                family_drop_workers=sum(".rc.drop" in body for name, body in bodies if "$fl_" in name),
                symbols=[name for name, _ in bodies], multiplies=ir.count("mul i64 "))


def machine(asm):
    return dict(workers=re.findall(r'<(' + WORKER + '|' + FAMILY + r')>:', asm),
                instructions=len(re.findall(r'^\s*[0-9a-f]+:\s+[0-9a-f]{2}\s', asm, re.M)))


def verify(results, require_fold):
    for key, row in results.items():
        case = key.split("-", 1)[1]
        if any(b["emitted_sha256"] != row["raw"]["sha256"] for b in row["builds"]):
            raise RuntimeError(f"{key}: repeated client builds emitted different IR")
        if case == "dictionary":
            continue  # dictionary specialization can remove the calls completely
        raw = row["raw"]
        expected = 2 if case in ("live", "family-live") else 1
        if case in FAMILIES and raw["family_drop_workers"] != int(case == "family-live"):
            raise RuntimeError(f"{key}: only the boxed family worker must drop an argument")
        if raw["unique_bodies"] != expected:
            raise RuntimeError(f"{key}: expected {expected} distinct bodies, got {raw}")
        if require_fold and key.startswith("candidate-") and raw["workers"] != expected:
            raise RuntimeError(f"{key}: expected {expected} shared worker(s), got {raw['symbols']}")


def response(proc):
    if not select.select([proc.stdout], [], [], 180)[0]:
        proc.kill()
        raise TimeoutError("object server did not respond")
    return proc.stdout.readline().strip()


def server(stack, work, stage, compiler):
    proc = stack.enter_context(subprocess.Popen(
        [compiler, "--serve-object", "--interfaces", stage / "base.cpk",
         "--objects", stage / "base-objects.json"], cwd=work, text=True,
        stdin=subprocess.PIPE, stdout=subprocess.PIPE))
    if response(proc) != "ready":
        raise RuntimeError("object server failed to start")
    return proc


def send(proc, name, src, ir, layers, **options):
    request = dict(name=name, source=str(src), ir=str(ir), layers=layers, **options)
    proc.stdin.write(json.dumps(request) + "\n")
    proc.stdin.flush()
    reply = response(proc)
    if not reply or json.loads(reply)["status"]:
        raise RuntimeError(f"{src}: {reply}\n{Path(str(ir) + '.diagnostics').read_text()}")


def builder(stack, fresh, provider_source=provider_source, transform=None, *, imports=()):
    """Build against a cached provider. Optional transform(work, case) edits
    bench.ll in place and returns extra link inputs for the client executable.
    Record the original IR digest before any instrumentation or rewriting.
    """
    @lru_cache(None)
    def prepare(out, stage, compiler):
        # Compile and discard the source before opening an independent client
        # session. The usual --emit-object route copies the entire base archive
        # per fixture. Use the bootstrap's own small incremental layer instead.
        out.mkdir(exist_ok=True)
        rlib = Path(os.environ.get("CINCH_BOOTSTRAP_RLIB",
                    ROOT / "tools/cinch-bootstrap/target/release/libcinch_bootstrap.rlib")).resolve()
        run(out, "rustc", "--edition", "2021", DATA / "shape-delta.rs", "--extern",
            f"cinch_bootstrap={rlib}", "-L", f"dependency={rlib.parent / 'deps'}", "-o", "delta")
        # Each sibling import depends only on the common base. Compile
        # independently so clients cannot read any of their sources.
        layers, objects, hashes = [], [], {}
        for index, (module, source) in enumerate((("fixture/provider", provider_source), *imports)):
            target = out / f"import-{index}" if index else out
            target.mkdir(exist_ok=True)
            with tempfile.TemporaryDirectory(dir=target) as directory, ExitStack() as once:
                src = Path(directory) / (module + ".cinch")
                src.parent.mkdir(parents=True)
                src.write_text(source())
                hashes[module] = digest(src)
                send(server(once, target, stage, compiler), module, src, target / "provider.ll",
                     [], abi=str(target / "layer.cpk"))
            run(target, CLANG, "-O2", "-c", "provider.ll", "-o", "provider.o")
            delta = run(target, out / "delta", stage / "base.cpk", "layer.cpk").stdout
            (target / "delta.json").write_text(delta)
            layers.append(dict(cpk=str(target / "layer.cpk"), key=digest(target / "layer.cpk"),
                               delta=str(target / "delta.json")))
            objects.append(target / "provider.o")
        proc = None if fresh else server(stack, out, stage, compiler)
        return proc, layers, objects, hashes

    def build(work, stage, compiler, link_flags, **options):
        out = work.parent / (work.name.split("-", 1)[0] + "-provider")
        proc, layers, objects, hashes = prepare(out, stage, compiler)
        cfg = json.loads((stage / "base-objects.json").read_text())
        libs = ["-ldl", "-lpthread", "-lm"] if sys.platform.startswith("linux") else []
        start = time.perf_counter_ns()
        with ExitStack() as once:
            client = proc or server(once, out, stage, compiler)
            send(client, "Main", work / "Main.cinch", work / "bench.ll", layers, client="release-ir")
        emitted = time.perf_counter_ns()
        emitted_hash = digest(work / "bench.ll")
        extra = transform(work, options["case"]) if transform else ()
        flags = options.get("clang_flags", ())
        if callable(flags):
            flags = flags(work, out)
        run(work, CLANG, "-O2", *flags, "-c", "bench.ll", "-o", "bench.o")
        run(work, CLANG, "bench.o", *extra, *objects, "../driver.o", cfg["object"],
            cfg["runtime_archive"], *libs, *link_flags, "-o", "bench")
        return dict(clang_flags=flags, fresh_client=proc is None,
                    build_ns=time.perf_counter_ns() - start, emit_ns=emitted - start,
                    import_sources=hashes, provider_source_sha256=hashes["fixture/provider"], provider_object_sha256=digest(out / "provider.o"),
                    layer_sha256=layers[0]["key"], emitted_sha256=emitted_hash)
    return build


def main(cases=CASES):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", choices=cases, help="restrict the run to a case (repeatable)")
    parser.add_argument("--fresh-client", action="store_true",
                        help="restart the compiler for each timed client build")
    with ExitStack() as stack:
        benchmark(description=__doc__, name="shape-sharing", cases=cases, source=source,
                  metrics=metrics, machine_metrics=machine, verify=verify, driver=DATA / "boolean-dispatch.c",
                  link_flags=("-Wl,--gc-sections",) if sys.platform.startswith("linux") else (),
                  count_env="BOOLEAN_COUNT", validate=validate, parser=parser,
                  builder_factory=lambda args: builder(stack, args.fresh_client))


if __name__ == "__main__":
    main()
