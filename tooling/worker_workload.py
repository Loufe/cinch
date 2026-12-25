"""CT-200. Exercise pipeline fusion, observation fusion and handwritten code."""
from functools import lru_cache
import json
from pathlib import Path
import tempfile

from callback_benchmark import DATA, ROOT, digest, run

CASES = ("countdown", "renamed", "cut", "cursor", "imported", "manual", "observation")
PIPELINES = CASES[:-2]
DRIVER = DATA / "boolean-dispatch.c"
COUNT = "BOOLEAN_COUNT"
FIXTURES = ROOT / "seed/tests/cinch/fold_loops"
MACHINE = "import data/machine (eq-i64, wrapping-add-i64, wrapping-mul-i64, wrapping-sub-i64)\n"
MAIN = """
foreign import ccall "boolean_start" begin: [IO] I64
foreign import ccall "boolean_end" finish: I64 -> [IO] I64

main: [IO] Int
main = do
  n <- begin
  _end <- finish (run n)
  0
"""


def source(case):
    if case not in CASES:
        raise ValueError(case)
    if case == "observation":
        return MACHINE + (DATA / "worker-observation.cinch").read_text() + MAIN
    if case == "manual":
        return MACHINE + """
#[diverges]
loop: I64 -> I64 -> I64
loop n acc =
  if eq-i64 n 0 then acc
  else loop (wrapping-sub-i64 n 1) (wrapping-add-i64 (wrapping-mul-i64 acc 3) (wrapping-add-i64 n 1))

#[noinline]
run: I64 -> I64
run n = loop n 0
""" + MAIN
    # Retain exactly the static function prefix and entry factories exercised
    # by the Stage 3 regression tests. Replace literal calls with runtime inputs.
    if case == "cursor":
        text = (FIXTURES / "clause_bindings.cinch").read_text()
        return text[:text.index("main: Int")] + """run: I64 -> I64
run n = wrapping-add-i64 (factory n) (direct n)
""" + MAIN
    text = (FIXTURES / "countdown.cinch").read_text()
    text = MACHINE + text[text.index("data Step"):text.index("#[noinline]")]
    consumer = "cut" if case == "cut" else "add"
    text += f"#[noinline]\nrun: I64 -> I64\nrun n = drain (advance bump) {consumer} 0 n\n"
    if case == "renamed":
        for old, new in (("drain", "reduce"), ("advance", "fetch"), ("Step", "Item"),
                         ("Emit", "Yield"), ("Reply", "Response"), ("consume", "update")):
            text = text.replace(old, new)
    if case == "imported":
        text = "import fixture/provider (stamp)\n" + text.replace(
            "bump n = wrapping-add-i64 n 1", "bump n = stamp n")
    return text + MAIN


def validate(case, count, outputs):
    modulus = 1 << 64
    if case == "cursor":
        result = (count + 1) * (count + 8) + count * (count + 9)
    elif case == "cut":
        result = count * (count + 3) // 2 - (14 if count >= 4 else 0)
    else:
        # Sum (k+2)*3^k over k=0..count-1. Retain two low bits of
        # extra precision so both divisions by two remain exact.
        power = pow(3, count, modulus * 4)
        result = (count * power + (power - 1) // 2) // 2
    return outputs == [result % modulus, 0]


def packages(stack):
    """Use one source-removed package for native compilation and proof replay."""
    @lru_cache(None)
    def prepare(compiler, interfaces, manifest):
        root = Path(stack.enter_context(tempfile.TemporaryDirectory())).resolve()
        src = root / "fixture/provider.cinch"
        src.parent.mkdir()
        src.write_bytes((DATA / "worker-provider.cinch").read_bytes())
        run(root, compiler, "--emit-object", "--interfaces", interfaces, "--objects", manifest,
            "fixture/provider.cinch", "provider.ll", "provider.o", "provider.cpk")
        src.unlink()
        cfg = json.loads(manifest.read_text())
        obj, package = root / "provider.o", root / "provider.cpk"
        cfg.update(object=str(obj), object_sha256=digest(obj),
                   metadata=str(package), metadata_sha256=digest(package))
        path = root / "objects.json"
        path.write_text(json.dumps(cfg))
        return package, path

    def provider(case, scratch, compiler, interfaces, manifest):
        return prepare(compiler, interfaces, manifest) if case == "imported" else None

    return provider
