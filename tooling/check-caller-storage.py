"""Check the packed boundary that a combined test project can specialize away."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "seed/tests/cinch/caller_storage"


def check(stage, work, retaining, renamed):
    def source_for(case):
        source = (CASES / f"{case}.cinch").read_text()
        if renamed:
            names = {"visit": "inspect", "decide": "pick", "add": "offset"}
            return re.sub(r"(?<!hiding \()\b(visit|decide|add)\b", lambda m: names[m[0]], source)
        return source

    base = stage / "base-objects.json"
    provider = json.loads(base.read_text())
    compiler = stage / "cinch"
    visitor = "retain" if retaining else "visitor"
    (work / "fixture/visitor.cinch").write_text(source_for(visitor))

    def emit(mode, inputs, *args):
        result = subprocess.run(
            [compiler, *mode, "--interfaces", inputs.with_suffix(".cpk"),
             "--objects", str(inputs) + "-objects.json", *args], cwd=work
        )
        if result.returncode:
            print((work / (args[1] + ".diagnostics")).read_text(), file=sys.stderr)
            result.check_returncode()

    emit(["--emit-object"], stage / "base", "fixture/visitor.cinch",
         "visitor.ll", "visitor.o", "visitor.cpk")
    manifest = {"schema": 1, "target": provider["target"]}
    for key, suffix in (("object", "o"), ("metadata", "cpk")):
        path = work / f"visitor.{suffix}"
        manifest[key] = str(path)
        manifest[key + "_sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
    (work / "visitor-objects.json").write_text(json.dumps(manifest))
    for case in ("recursive", "explicit"):
        source = source_for(case)
        for save in (False, True):
            entry = source
            if save:
                entry = entry.replace("32 False", "32 True").replace("== 20", "== 12")
            (work / "Main.cinch").write_text(entry)
            emit(["--emit-ir", "--release"], work / "visitor", "Main.cinch", "client.ll")
            ir = (work / "client.ll").read_text()
            slots = re.findall(r"%fslot\d+ = alloca (.*)", ir)
            expected = [] if retaining else ["[6 x i64], align 8"]
            if slots != expected:
                raise RuntimeError((visitor, case, save, slots, expected))
            subprocess.run(
                [os.getenv("CINCH_CLANG", "clang"), "-O2", "client.ll", "visitor.o",
                 provider["runtime_archive"], "-o", "client"], cwd=work, check=True
            )
            run = subprocess.run(
                [work / "client"], cwd=work, text=True, capture_output=True, timeout=10,
                env=dict(os.environ, CINCH_ALLOC_STATS="1", CINCH_RC_DEBUG="1", CINCH_LEAK_CHECK="1")
            )
            print(visitor, case, save, run.stderr, flush=True)
            count = 32 if retaining else int(save)
            stats = f"header-blocks={count} header-bytes={48 * count} "
            if run.returncode != int(retaining) or stats not in run.stderr or "leaked=0" not in run.stderr:
                raise RuntimeError((visitor, case, save, run.returncode, run.stderr))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path, nargs="?", default=ROOT / "build/bootstrap/stage3")
    parser.add_argument("--renamed", action="store_true")
    args = parser.parse_args()
    for retaining in (False, True):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory).resolve()
            (work / "fixture").mkdir()
            check(args.stage.resolve(), work, retaining, args.renamed)
