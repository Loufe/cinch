"""Time fresh fast builds of a rendered Stage 3 compiler on Apple Silicon.

Run with the stage3 directory produced by tooling/bootstrap.sh check. The
timed interval includes launching the release builder and linking the image.
Source preparation, bootstrap and the changed-source smoke run separately.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
BUILDER = ROOT / "tools/cinch-stage4/target/release/cinch-stage4"


def check_profile_names(stage, names):
    # LLVM uses the input path when source_filename is absent. A shared
    # synthetic name also aliases private helpers in unrelated modules.
    owners = {}
    for name in names:
        ir = "main.ll" if name == "Main" else "unit.ll"
        path = stage / "modules" / name.replace("/", "__") / ir
        with path.open("rb") as source:
            identity = next((line.strip() for line in source if line.startswith(b"source_filename = ")), None)
        if not identity or b'""' in identity or b"/" in identity or b"\\" in identity:
            raise RuntimeError(f"missing or path-dependent profile name for {name}: {identity!r}")
        if identity in owners:
            raise RuntimeError(f"{name} and {owners[identity]} share a profile name")
        owners[identity] = name


def materialize(stage, corpus):
    modules = json.loads((stage / "modules.json").read_text())["modules"]
    names = sorted(set(modules) - {"Main"}) + ["Main"]
    check_profile_names(stage, names)
    manifest = []
    for name in names:
        path = name + ".cinch"
        source = stage / "modules" / name.replace("/", "__") / path
        (corpus / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, corpus / path)
        manifest.append(f'[[module]]\npath = "{path}"\n')
    (corpus / "package.toml").write_text("".join(manifest))
    return len(names)


PROBES = [
    ("salsa_compiler/cinch_build_default_query_cache_end_to_end", 42),
    ("arrays/array_test_interfaces", 0),
    ("cinch_stage4/shared_apply", 42),
    ("termination_regressions/a_local_letrec_member_descending_structurally_is_admitted", 0),
    ("cinch_stage4/tuple_rows", 70),
    ("cinch_stage4/tuple_borrow", 42),
    ("cinch_stage4/family_lengths", 42),
]


# These clients import library modules and need a worker with the full
# base interface package and the corresponding library object at link time.
LIBRARY_PROBES = [
    ("cinch_stage4/wide_words", 42),
    ("cinch_stage4/guarded_counter", 42),
    ("cinch_stage4/offset_bounds", 42),
    ("direct_apply_pe/retained_word", 42),
    ("cinch_stage4/unary_apply", 42),
    ("cinch_stage4/wide_divisor", 42),
    ("cinch_stage4/descriptor_mask", 42),
    ("cinch_stage4/arena_reuse", 42),
    ("string_fast/boundaries", 0),
    ("syntax_island_mask/offsets", 42),
    ("syntax_island_mask/nested", 42),
    ("syntax_island_mask/mixed", 42),
    ("csr/specialized_niche", 42),
    ("opt_elision_and_niche/niche_disjoint_multi_payload_and_gap_nullary", 42),
    ("opt_elision_and_niche/niche_obj_single_and_multi_nullary_leak_free", 42),
    ("opt_elision_and_niche/niche_nested_obj_avoids_sentinel_collision", 42),
    ("opt_elision_and_niche/niche_refined_immediate_nat_uses_even_sentinels", 42),
]


def run_probe(work, compiler, source, expected, ir, *objects):
    if source == "cinch_stage4/unary_apply":
        shapes = [body for body in (work / ir).read_bytes().split(b"\ndefine ")
                  if b"#apply." in body.split(b"\n", 1)[0]]
        if not shapes or any(b" = alloca " in body.split(b"\n}", 1)[0] for body in shapes):
            raise RuntimeError(f"{compiler} expected a frame-free word callback")
    if source == "cinch_stage4/descriptor_mask":
        # Exit status alone cannot detect missing pointer bits on immediates.
        mask = b"[i64 0, i64 65, i64 -9223372036854775808, i64 1]"
        if mask not in (work / ir).read_bytes():
            raise RuntimeError(f"{compiler} lost a pointer at the mask boundary")
    subprocess.run(["clang", "-Wl,-dead_strip", ir, *objects, "-o", "probe"],
                   cwd=work, check=True)
    result = subprocess.run([work / "probe"], cwd=work, timeout=5,
                            env=dict(os.environ, CINCH_RC_DEBUG="1", CINCH_LEAK_CHECK="1"))
    if result.returncode != expected:
        raise RuntimeError(f"{compiler} compiled {source} to exit {result.returncode}")


def smoke(work, compiler, archive):
    # Reuse the same input and output names to catch stale compilation.
    for source, expected in PROBES:
        shutil.copyfile(ROOT / "seed/tests/cinch" / (source + ".cinch"), work / "probe.cinch")
        (work / "probe.ll").unlink(missing_ok=True)
        subprocess.run([compiler, "--emit-ir-only", "probe.cinch", "probe.ll"],
                       cwd=work, check=True, timeout=15)
        if source == "cinch_stage4/shared_apply":
            ir = (work / "probe.ll").read_bytes()
            # Both entry points must survive for partial application, but
            # their identical frame and ownership code should be emitted once.
            helpers = [line.split(b"(", 1)[0].split()[-1] for line in ir.splitlines()
                       if line.startswith(b'define internal i64 @"cinch.typed.#apply.')]
            if len(helpers) != 1 or ir.count(b"tail call i64 " + helpers[0] + b"(") != 2:
                raise RuntimeError(f"{compiler} failed to share the two closure apply bodies")
        if source == "cinch_stage4/tuple_rows":
            ir = (work / "probe.ll").read_bytes()
            if b"call ptr @cinch.typed.alloc.ctor." in ir:
                raise RuntimeError(f"{compiler} allocated a tuple for local pattern matching")
        run_probe(work, compiler, source, expected, "probe.ll", archive)

    # Neither a wrapped zero nor a wrapped positive value is a valid U64.
    for fixture, literal in (("word_overflow", "18446744073709551616"),
                             ("word_negative", "-18446744073709551615")):
        source = ROOT / "seed/tests/cinch/cinch_stage4" / (fixture + ".cinch")
        shutil.copyfile(source, work / "probe.cinch")
        diagnostics = work / "probe.ll.diagnostics"
        diagnostics.unlink(missing_ok=True)
        result = subprocess.run([compiler, "--emit-ir-only", "probe.cinch", "probe.ll"],
                                cwd=work, timeout=15)
        if result.returncode != 4 or f"{literal} is out of range for U64" not in diagnostics.read_text():
            raise RuntimeError(f"{compiler} failed to diagnose {fixture}")

    # Recursive local calls use binder IDs, including calls between siblings.
    for fixture in ("a_local_letrec_self_loop_is_refused", "a_local_letrec_sibling_cycle_is_refused"):
        source = ROOT / "seed/tests/cinch/termination_regressions" / (fixture + ".cinch")
        shutil.copyfile(source, work / "probe.cinch")
        diagnostics = work / "probe.ll.diagnostics"
        diagnostics.unlink(missing_ok=True)
        result = subprocess.run([compiler, "--emit-ir-only", "probe.cinch", "probe.ll"],
                                cwd=work, timeout=15)
        if result.returncode != 4 or b"local recursive function" not in diagnostics.read_bytes():
            raise RuntimeError(f"{compiler} failed to diagnose {fixture}")


def worker_refusal(work, compiler, package, config, expected):
    # Exercise the real CLI, including errno loads and diagnostic output.
    result = subprocess.run(
        [compiler, "--serve-object", "--interfaces", package, "--objects", config],
        input=b"quit\n", cwd=work, capture_output=True, timeout=10,
    )
    if result.returncode != 7 or expected not in result.stdout:
        raise RuntimeError(f"{compiler} failed the {expected!r} refusal probe: {result!r}")
    return result.stdout, result.stderr


def proof_smoke(work, builder, corpus):
    # Exercise the same checker and adversarial certificates as bootstrap_proof
    # under the fast integer representation, outside the timed interval.
    root = work / "proof"
    (root / "cinch").mkdir(parents=True)
    shutil.copyfile(corpus / "cinch/proof.cinch", root / "cinch/proof.cinch")
    shutil.copyfile(ROOT / "compiler/programs/Run.Proof.cinch", root / "Main.cinch")
    (root / "package.toml").write_text(
        '[[module]]\npath = "cinch/proof.cinch"\n[[module]]\npath = "Main.cinch"\n')
    runner = work / "check-proof"
    subprocess.run([builder, "build", ROOT / "packages/stdlib", root, "-o", runner],
                   cwd=work, check=True, timeout=30)
    for value in (0, 1, 7, 24):
        (work / "case.txt").write_text(json.dumps(dict(mode="selftest", input=value)))
        report = work / "proof-report.txt"
        report.unlink(missing_ok=True)
        result = subprocess.run([runner], cwd=work, timeout=10)
        if result.returncode or not report.exists() or report.stat().st_size:
            failures = report.read_text() if report.exists() else "missing report"
            raise RuntimeError(f"fast proof selftest failed for {value} (exit {result.returncode}) {failures}")
    print("fast arithmetic certificate checks passed")


def invalid_layer_requests(work, request):
    """Check that unit errors still take precedence over export summary errors."""
    layer, *others = request["layers"]
    delta = json.loads(Path(layer["delta"]).read_text())
    for unit in delta["units"]:
        unit["lss"] = {"called_params": False}
    for i, message in enumerate(("malformed runtime object lss summary",
                                 "invalid or duplicate runtime object unit")):
        if i:
            delta["units"].append(delta["units"][0])
        path = work / f"bad-layer-{i}.json"
        path.write_text(json.dumps(delta, sort_keys=True))
        replacement = dict(layer, delta=str(path), key=hashlib.sha256(path.read_bytes()).hexdigest())
        ir = path.with_suffix(".ll")
        job = dict(request, layers=[replacement, *others], ir=str(ir), abi=str(path.with_suffix(".cpk")))
        yield json.dumps(job), ir.with_suffix(".ll.diagnostics"), "bootstrap.object: " + message


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage3", type=Path)
    parser.add_argument("--builder", type=Path, default=BUILDER)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    stage = args.stage3.resolve()
    objects = json.loads((stage / "base-objects.json").read_text())
    archive = objects["runtime_archive"]
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        corpus = work / "compiler"
        count = materialize(stage, corpus)
        times = []
        hashes = set()
        for i in range(args.runs):
            folder = work / str(i)
            folder.mkdir()
            image = folder / "fast"
            cmd = [args.builder.resolve(), "build", ROOT / "packages/stdlib", corpus, "-o", image]
            start = time.perf_counter()
            subprocess.run(cmd, check=True, cwd=folder)
            times.append((time.perf_counter() - start) * 1000)
            hashes.add(hashlib.sha256(image.read_bytes()).digest())
        if len(hashes) != 1:
            raise RuntimeError("fresh builds produced different images")
        print(f"{count} compiler sources plus stdlib, median wall {statistics.median(times):.2f} ms",
              flush=True)
        proof_smoke(work, args.builder.resolve(), corpus)
        # Reuse the compiler modules with a test entry, outside the timed builds.
        for suite, case in (
            ("cinch_stage4", "external_selection"),
            ("cinch_stage4", "core_normal_form"),
            ("stage4_soa", "index_range"),
            ("cinch_stage4", "literal_receiver"),
        ):
            shutil.copyfile(ROOT / f"seed/tests/cinch/{suite}/{case}.cinch",
                            corpus / "Main.cinch")
            runner = work / f"check-{case}"
            subprocess.run([args.builder.resolve(), "build", ROOT / "packages/stdlib", corpus,
                            "-o", runner], cwd=work, check=True, timeout=30)
            status = subprocess.run([runner], cwd=work, timeout=10).returncode
            if status != 42:
                raise RuntimeError(f"{case} failed (exit {status})")
            print(f"fast {case} passed")
        for compiler in (stage / "cinch", image):
            smoke(work, compiler, archive)
            print(f"{compiler.name} passed {len(PROBES)} executable probes")
        # The second refusal requires admitting the entire real interface
        # package, before attempting to open the object configuration.
        for package, config, expected in (
            ("missing.cpk", stage / "base-objects.json", b"SysNotFound"),
            (stage / "base.cpk", "missing.json", b"cannot read runtime object configuration"),
        ):
            normal, fast = (worker_refusal(work, exe, package, config, expected)
                            for exe in (stage / "cinch", image))
            if normal != fast:
                raise RuntimeError(f"worker refusal differs: {normal!r} vs {fast!r}")
            print(f"worker diagnostics match for {expected.decode()}")
        # Exercise distinct compilations in the same process, including
        # recovery from invalid input and cleanup between phase arenas.
        # Check both sides of NonZero. The wide divisor in LIBRARY_PROBES
        # has the same low word as the invalid literal here.
        refusals = [
            ("safe_division/a_zero_literal_divisor_is_refused", "integer literal 0 is not a NonZero Nat"),
            ("cinch_stage4/wrapping_counter", "not proved terminating"),
        ]
        requests = ["invalid"]
        diagnostics = {}
        for source, message in refusals:
            path = ROOT / "seed/tests/cinch" / (source + ".cinch")
            shutil.copyfile(path, work / path.name)
            ir = path.stem + ".ll"
            diagnostics[work / (ir + ".diagnostics")] = message
            requests.append(json.dumps(dict(client="ir", name="Main", source=path.name,
                                            ir=ir, layers=[])))
        first_valid = len(requests)
        outputs = []
        for i, (source, _) in enumerate(PROBES + LIBRARY_PROBES):
            path = f"entrée{i}.cinch"
            shutil.copyfile(ROOT / "seed/tests/cinch" / (source + ".cinch"), work / path)
            ir = work / f"client{i}.ll"
            outputs.append(ir)
            requests.append(json.dumps(dict(client="ir", name="Main", source=path,
                                            ir=ir.name, layers=[]), ensure_ascii=False))
        # Exercise the entry request with interface publication enabled.
        # Neither worker should repack its dependencies into build/.
        entry = work / "entry.cinch"
        shutil.copyfile(ROOT / "seed/tests/cinch/cinch_stage4/family_lengths.cinch", entry)
        entry_files = [work / ("entry.ll" + suffix) for suffix in ("", ".cpk", ".manifest.json")]
        requests.append(json.dumps(dict(client="interfaces", save_build=False, name=entry.name,
                                        source=entry.name, ir=entry_files[0].name, layers=[])))
        # Exercise library compilation too. Identical IR can still hide
        # lost method families in the packed interface used by dependents.
        layers = {}
        modules = ("cinch/proof", "cinch/epoch", "cinch/host", "cinch/body-scope", "cinch/parse/boundary",
                   "cinch/total-rules", "cinch/property-laws", "cinch/source-forward-fixtures",
                   "cinch/packed-body", "cinch/structural", "cinch/source-natural-witness", "cinch/lowering-scope",
                   "cinch/stage4/driver", "cinch/stage4/macho", "cinch/manifest")
        # Exercise the worker with dependency layers as well as base-only
        # requests. Each fixture supplies its prerequisites in load order.
        documents = ("cinch/packed-body", "cinch/document")
        dependencies = {
            "cinch/interface": documents,
            "cinch/package-write": documents,
            "cinch/bench-runner": documents + (
                "cinch/ast", "cinch/host", "cinch/target", "cinch/lowering-scope",
                "cinch/parallel", "cinch/runtime-ir/discovery",
            ),
            "cinch/stage4/classes": ("cinch/soa/index", "cinch/soa/storable"),
        }
        modules += tuple(dependencies)
        manifest = json.loads((stage / "modules.json").read_text())["modules"]
        invalid_layers = []
        for name in modules:
            imports = []
            for dependency in dependencies.get(name, ()):
                folder = stage / "modules" / dependency.replace("/", "__")
                imports.append(dict(cpk=str(folder / "layer.cpk"), delta=str(folder / "delta.json"),
                                    key=manifest[dependency]["layer_sha256"]))
            module = stage / "modules" / name.replace("/", "__")
            ir = work / (module.name + ".ll")
            abi = ir.with_suffix(".cpk")
            roots = module / "roots.json"
            layers[ir] = module / "unit.ll"
            layers[abi] = module / "layer.cpk"
            request = dict(name=name, source=str(module / (name + ".cinch")),
                           ir=str(ir), abi=str(abi), layers=imports,
                           roots=str(roots) if roots.exists() else "")
            if name == "cinch/interface":
                invalid_layers = list(invalid_layer_requests(work, request))
            requests.append(json.dumps(request))
        # Recover from malformed imports before loading their valid versions.
        if not invalid_layers:
            raise RuntimeError("missing layered interface fixture")
        requests[first_valid:first_valid] = [job for job, _, _ in invalid_layers]
        # Recover after invalid UTF-8, preserve raw multibyte paths across
        # individual reads, accept CRLF and dispatch the last line at EOF.
        data = b"\xff\n" + "\r\n".join(requests).encode()
        reference = None
        for compiler in (stage / "cinch", image):
            for diagnostic in diagnostics:
                diagnostic.unlink(missing_ok=True)
            for _, diagnostic, _ in invalid_layers:
                diagnostic.unlink(missing_ok=True)
            for ir in [*outputs, *entry_files, *layers]:
                ir.unlink(missing_ok=True)
                ir.with_suffix(".ll.diagnostics").unlink(missing_ok=True)
            worker = subprocess.run(
                [compiler, "--serve-object", "--interfaces", stage / "base.cpk",
                 "--objects", stage / "serve-base-objects.json"],
                input=data, cwd=work, capture_output=True, timeout=20, check=False,
            )
            expected = b'ready\n{"status":1}\n{"status":1}\n'
            expected += b'{"status":4}\n' * len(refusals)
            expected += b'{"status":7}\n' * len(invalid_layers)
            expected += b'{"status":0}\n' * (len(requests) - first_valid - len(invalid_layers))
            if worker.returncode or worker.stdout != expected or worker.stderr:
                raise RuntimeError(f"{compiler} failed the worker protocol probe: {worker!r}")
            for _, diagnostic, message in invalid_layers:
                if diagnostic.read_text().strip() != message:
                    raise RuntimeError(f"{compiler} gave the wrong layer error in {diagnostic}")
            for diagnostic, message in diagnostics.items():
                if message not in diagnostic.read_text():
                    raise RuntimeError(f"{compiler} failed to diagnose {diagnostic.name}")
            if any((work / "build" / ("entry" + suffix)).exists()
                   for suffix in (".cpk", ".manifest.json")):
                raise RuntimeError(f"{compiler} wrote an unrequested standalone package")
            emitted = [ir.read_bytes() for ir in outputs]
            if not all(emitted) or len(set(emitted)) != len(outputs):
                raise RuntimeError(f"{compiler} emitted empty or stale IR")
            for path in entry_files:
                if not path.stat().st_size:
                    raise RuntimeError(f"{compiler} emitted an empty {path.name}")
                emitted.append(path.read_bytes())
            if reference is not None and emitted != reference:
                raise RuntimeError("fast and normal worker outputs differ")
            for artifact, original in layers.items():
                if artifact.read_bytes() != original.read_bytes():
                    raise RuntimeError(f"{compiler} differs from Stage 3 for {original}")
            for ir, (source, code) in zip(outputs[len(PROBES):], LIBRARY_PROBES):
                run_probe(work, compiler, source, code, ir, objects["object"], archive)
            reference = emitted
            print(f"{compiler.name} recovered from invalid input and compiled {len(outputs)} clients")
        print(f"worker LLVM IR, entry outputs and {len(modules)} compiler module interfaces match byte for byte")


if __name__ == "__main__":
    main()
