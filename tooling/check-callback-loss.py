"""Exercise the stats channel against separately compiled callback providers."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "seed/tests/cinch/callback_loss"
STAGE = ROOT / "build/bootstrap/stage3"


def run(work, *args, env=None):
    result = subprocess.run(args, cwd=work, text=True, capture_output=True, env=env)
    if result.returncode:
        notes = "".join(p.read_text() for p in work.glob("*.diagnostics"))
        raise RuntimeError(f"{args}: {result.stdout}{result.stderr}{notes}")
    return result.stdout + result.stderr


def provider(work):
    config = json.loads((STAGE / "base-objects.json").read_text())
    run(work, STAGE / "cinch", "--emit-object", "--interfaces", STAGE / "base.cpk",
        "--objects", STAGE / "base-objects.json", "Provider.cinch", "Provider.ll",
        "Provider.o", "Provider.cpk")
    for key, name in (("object", "Provider.o"), ("metadata", "Provider.cpk")):
        config[key] = str(work / name)
        config[key + "_sha256"] = hashlib.sha256((work / name).read_bytes()).hexdigest()
    (work / "objects.json").write_text(json.dumps(config))
    (work / "Provider.cinch").unlink()
    return config["runtime_archive"]


def check(work, runtime, name, source, expected):
    (work / "Main.cinch").write_text(source)
    start = time.perf_counter()
    args = ["--interfaces", "Provider.cpk", "--objects", "objects.json", "Main.cinch"]
    log = run(work, STAGE / "cinch", "--emit-ir", "--lss-stats", *args, "test.ll")
    elapsed = time.perf_counter() - start
    ir = (work / "test.ll").read_text()
    start = time.perf_counter()
    losses = re.findall(r"^lss first-loss: (.*)$", log, re.M)
    assert "lss stats:" in log and len(losses) == int(bool(expected)), log
    assert all(fragment in losses[0] for fragment in expected), log
    main = ir.split('define i64 @"cinch.typed.main"() {', 1)[1].split("\n}", 1)[0]
    allocations = main.count("call ptr @cinch_alloc")
    inspection = time.perf_counter() - start
    if name == "closed":
        run(work, STAGE / "cinch", "--emit-ir", *args, "plain.ll")
        assert ir == (work / "plain.ll").read_text()
    link = ["-ldl", "-lpthread", "-lm"] if sys.platform.startswith("linux") else []
    run(work, "clang", "test.ll", "Provider.o", runtime, *link, "-o", "test")
    result = subprocess.run([work / "test"], cwd=work, capture_output=True,
                            env=dict(os.environ, CINCH_LEAK_CHECK="1"))
    assert b"live=0 immortal=0 leaked=0" in result.stderr, result.stderr
    print(name, losses, f"exit={result.returncode} alloc={allocations}",
          f"emit={elapsed:.3f}s inspect={inspection*1e6:.0f}us", flush=True)
    assert result.returncode == (41 if name == "wrong" else 42)
    assert allocations == int(name == "allocated")


def suite(work, renamed):
    def source(name):
        text = (CASES / (name + ".cinch")).read_text()
        if renamed:
            for old, new in (("invoke", "performer"), ("step", "advance"),
                             ("relay", "forward"), ("dispatch", "submit"),
                             ("choose", "selector"), ("add", "offset")):
                text = text.replace(old, new)
        return text

    (work / "Provider.cinch").write_text(source("Provider"))
    runtime = provider(work)
    target = "advance" if renamed else "step"
    check(work, runtime, "missing", source("missing"),
          ["missing-summary at=", "performer" if renamed else "invoke", "arg=0", target, "in=main"])
    check(work, runtime, "escape", source("escape"),
          ["escape at=indirect", "arg=0", target, "submit" if renamed else "dispatch"])
    check(work, runtime, "budget", source("budget"),
          ["budget at=if", "selector" if renamed else "choose"])
    check(work, runtime, "closed", source("closed"), [])
    if not renamed:
        check(work, runtime, "nested", source("nested"),
              ["missing-summary at=", "invoke", "arg=0", "previous", "in=main"])
        # Duplicate the last target so the join has exactly 16 distinct members.
        boundary = source("budget").replace("  add16\n", "  add15\n")
        assert boundary != source("budget")
        check(work, runtime, "boundary", boundary, [])
        # Simulate an incorrect identity rewrite that drops one application.
        check(work, runtime, "wrong", source("closed").replace(
            "relay step (apply step 40)", "apply step 40"), [])
        check(work, runtime, "allocated", source("allocated"), [])


def seed_suite(work, compiler):
    (work / "Provider.cinch").write_text((CASES / "Provider.cinch").read_text())
    run(work, compiler, "emit-object", "Provider.cinch", "--package-module", "Provider",
        "-o", "Provider.o")
    (work / "Provider.cinch").unlink()
    client = work / "client"
    client.mkdir()
    for name, reason in (("missing", "missing-summary"), ("escape", "escape"),
                         ("budget", "budget"), ("closed", ""), ("renamed", "missing-summary")):
        path = "missing" if name == "renamed" else name
        source = (CASES / (path + ".cinch")).read_text()
        if name == "renamed":
            source = source.replace("step", "advance")
        (client / "Main.cinch").write_text(source)
        log = run(client, compiler, "emit-ir", "Main.cinch", "--package-object",
                  work / "Provider.o", "--no-inline", "-o", name + ".ll",
                  env=dict(os.environ, CINCH_LSS_STATS="1"))
        # The seed may also compile the base and run several simplifier rounds.
        losses = re.findall(r"^lss first-loss: (.* in=Main\..*)$", log, re.M)
        print(name, losses, flush=True)
        assert "lss stats:" in log and bool(losses) == bool(reason), log
        if reason:
            assert losses[0].startswith(reason + " "), log
        if name == "renamed":
            assert "target=Main.advance " in losses[0], log


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=Path, help="check this seed binary instead of Stage 3")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
        root = Path(directory)
        if options.seed:
            seed_suite(root, options.seed.resolve())
        else:
            for rename in (False, True):
                work = root / str(rename)
                work.mkdir()
                suite(work, rename)
