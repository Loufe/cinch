"""Measure dictionary specialization with two Stage 3 compilers on one provider."""
import argparse
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess
import time

from callback_benchmark import CLANG, ROOT, run, text_bytes


def algorithm(case, generic, n):
    # A non-linear recurrence keeps the monomorphic loop from collapsing to
    # a closed form. Check the full final word against an independent oracle.
    value = 0
    for _ in range(n):
        value = (value * value + 3) % (1 << 64)
    if value >= 1 << 63:
        value -= 1 << 64
    nested = case == "nested"
    ty = "Box (Box I64)" if nested else "I64"
    token = "(Wrap (Wrap (3: I64)))" if nested else "(3: I64)"
    param = "forall a. Step a => a" if generic else ty
    src = "import data/machine\n\n"
    if nested:
        src += "data Box a | Wrap a\n\n"
    if generic:
        src += """signature Step a
  step: a -> I64 -> I64

instance Step_I64: Step I64
  step k x = wrapping-add-i64 (wrapping-mul-i64 x x) k

"""
        if nested:
            src += """instance Step_Box: Step a => Step (Box a)
  step (Wrap inner) x = step inner x

"""
    else:
        arg = "(Wrap (Wrap k))" if nested else "k"
        src += f"""step: {ty} -> I64 -> I64
step {arg} x = wrapping-add-i64 (wrapping-mul-i64 x x) k

"""
    target = "step"
    if case == "chain":
        for i in range(10):
            src += f"""#[noinline]
link{i}: {param} -> I64 -> I64
link{i} token x = {target} token x

"""
            target = f"link{i}"
    workers = ["loop"]
    if case == "mutual":
        workers.append("alternate")
    elif case == "cycle":
        workers.extend(f"phase{i}" for i in range(1, 8))
    for name, successor in zip(workers, workers[1:] + workers[:1]):
        src += f"""#[noinline]
#[diverges]
{name}: {param} -> I64 -> I64 -> I64
{name} token n x =
  if n == 0 then x
  else {successor} token (wrapping-sub-i64 n 1) ({target} token x)

"""
    return src + f"""#[diverges]
main: Int
main = if loop {token} {n} 0 == ({value}: I64) then 0 else 1
"""


def atomic(generic, n, workers, mode="provider"):
    src = "import data/machine\n"
    if mode == "provider":
        src += "import effect/concurrent/atomic as atomic\nimport effect/concurrent/atomic (Relaxed)\n"
    else:
        # Keep the library implementations verbatim, omitting only the
        # module declarations and imports already provided by this client.
        library = (ROOT / "packages/stdlib/effect/concurrent/atomic.cinch").read_text()
        if mode == "source":
            src += "\n".join(line for line in library.splitlines()
                             if not line.startswith(("import ", "export ")))
        else:
            # Isolate borrowing and instruction selection from wrapper layout.
            src += "\n".join(line for line in library.splitlines()
                             if line.startswith("foreign import ") and
                             any(op in line for op in ("atomicLoad", "atomicFetchAdd", "atomicNew")))
            if generic:
                src += """

signature Add a
  add: AtomicCell -> a -> I64 -> [MVar] I64

instance Add_I64: Add I64
  add cell delta order = cell-fetch-add cell delta order
"""
    module = "atomic/" if mode == "provider" else ""
    if mode == "cell":
        cell = param = "AtomicCell"
        prefix, order = "cell-", "0"
        update = "add" if generic else "cell-fetch-add"
        constraint = "Add"
    else:
        cell = module + ("Atomic I64" if generic else "AtomicI64")
        param = module + "Atomic a" if generic else cell
        prefix, order = module + ("" if generic else "i64-"), "Relaxed"
        update = prefix + "fetch-add"
        constraint = module + "Num"
    ty = f"forall a. {constraint} a => {param} -> a" if generic else f"{param} -> I64"
    call = f"bump cell (1: I64) {n}"
    src += f"""

#[decreases(n)]
bump: {ty} -> I64 -> [MVar] I64
bump cell delta n =
  if n < 1 then 0
  else do
    _ <- {update} cell delta {order}
    bump cell delta (wrapping-sub-i64 n 1)

"""
    if workers == 1:
        effects = "MVar"
        work = f"  _ <- {call}\n"
        check = "if actual == " + str(n) + " then 0 else 1"
    else:
        effects = "Async r, Cancel r, IO, MVar"
        handles = "abcd"[:workers]
        result = ", ".join(["I64"] * workers)
        src += f"""#[diverges]
work: forall r. {cell} -> [{effects}] Result LoadError ({result})
work cell = withScope $ \\s -> do
"""
        for handle in handles:
            src += f"  {handle} <- spawn s (\\() -> Ok ({call}))\n"
        src += "  joinAllOrCancel s " + " ".join(handles) + "\n\n"
        work = "  result <- work cell\n"
        check = f"""case result of
    Ok _ -> if actual == {workers*n} then 0 else 1
    Err _ -> 2"""
    src += f"""#[diverges]
main: [{effects}] Int
main = do
  cell <- {prefix}new (0: I64)
{work}  actual <- {prefix}load cell {order}
  {check}
"""
    return src


def incremental(work, compiler, flags, source, runs):
    # A real body edit on every timed request, excluding session startup.
    src = work / "Main.cinch"
    edit = source.replace("then 0 else 1", "then 0 else 9")
    assert edit != source
    times = []
    previous = None
    with subprocess.Popen([compiler, "--serve-ir", *flags, src, "edit.ll"], cwd=work,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        try:
            if proc.stdout.readline() != "ready\n":
                raise RuntimeError("no --serve-ir handshake")
            for i in range(runs + 1):
                src.write_text(edit if i % 2 else source)
                start = time.perf_counter_ns()
                proc.stdin.write("\n")
                proc.stdin.flush()
                if proc.stdout.readline() != "0\n":
                    raise RuntimeError(f"resident compile failed in {work}")
                times.append(time.perf_counter_ns() - start)
                current = (work / "edit.ll").read_bytes()
                if current == previous:
                    raise RuntimeError(f"resident compile ignored body edit in {work}")
                previous = current
        finally:
            proc.stdin.close()
            src.write_text(source)
    if proc.returncode:
        raise RuntimeError("session failed")
    return times[1:]


def build(work, compiler, stage, source, repeats):
    manifest = stage / "base-objects.json"
    cfg = json.loads(manifest.read_text())
    flags = ["--interfaces", stage / "base.cpk", "--objects", manifest]
    work.mkdir(parents=True, exist_ok=True)
    (work / "Main.cinch").write_text(source)
    clean = []
    emit = []
    for _ in range(repeats):
        for name in ["bench.ll", "bench.o", "bench"]:
            (work / name).unlink(missing_ok=True)
        start = time.perf_counter_ns()
        run(work, compiler, "--emit-ir", "--release", *flags, "Main.cinch", "bench.ll")
        emit.append(time.perf_counter_ns() - start)
        run(work, CLANG, "-O2", "-c", "bench.ll", "-o", "bench.o")
        run(work, CLANG, "bench.o", cfg["object"], cfg["runtime_archive"],
            "-ldl", "-lpthread", "-lm", "-o", "bench")
        clean.append(time.perf_counter_ns() - start)
    (work / "bench.asm").write_text(run(work, "llvm-objdump", "-d", "bench.o").stdout)
    return dict(clean_ns=clean, emit_ns=emit, text_bytes=text_bytes(work),
                exe_bytes=(work / "bench").stat().st_size,
                edit_ns=incremental(work, compiler, flags, source, repeats))


def main():
    cases = ["recursive", "nested", "chain", "mutual", "cycle", "atomic1", "atomic2", "atomic4"]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--atomic-mode", choices=["provider", "source", "cell"], default="provider")
    parser.add_argument("--cases", nargs="+", choices=cases, default=cases)
    parser.add_argument("baseline", type=Path, help="Stage 3 directory with provider")
    parser.add_argument("candidate", type=Path, help="Stage 3 directory")
    parser.add_argument("out", type=Path)
    parser.add_argument("--count", type=int, default=2_000_000)
    parser.add_argument("--builds", type=int, default=3)
    parser.add_argument("--runs", type=int, default=7)
    args = parser.parse_args()
    out, base = args.out.resolve(), args.baseline.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if min(args.runs, args.count, args.builds) <= 0:
        parser.error("counts must be positive")
    refs = ROOT / "benchmarks/dictionaries"
    run(out, "rustc", "-O", refs / "atomic.rs", "-o", "rust")
    run(out, "clang++", "-std=c++17", "-O3", "-pthread", refs / "atomic.cpp", "-o", "cpp")
    (out / "config.json").write_text(json.dumps(
        {key: str(value) if isinstance(value, Path) else value
         for key, value in vars(args).items()}, indent=2) + "\n")
    rng = random.Random(675)
    for case in args.cases:
        workers = int(case[-1]) if case.startswith("atomic") else 1
        items = {}
        for generic in [True, False]:
            source = (atomic(generic, args.count, workers, args.atomic_mode) if case.startswith("atomic")
                      else algorithm(case, generic, args.count))
            for label, stage in [("base", base), ("new", args.candidate.resolve())]:
                key = label + ("-generic" if generic else "-mono")
                metrics = build(out / case / key, stage / "cinch", base, source, args.builds)
                items[key] = dict(metrics, samples_ns=[])
        commands = {key: (out / case / key, "./bench") for key in items}
        if case.startswith("atomic"):
            for key in ["rust", "cpp"]:
                items[key] = dict(samples_ns=[])
                commands[key] = (out, "./" + key, str(args.count), str(workers))
        env = dict(os.environ, CINCH_THREADS=str(workers))
        for i in range(args.runs + 1):
            order = list(items)
            rng.shuffle(order)
            for key in order:
                start = time.perf_counter_ns()
                run(*commands[key], env=env)
                elapsed = time.perf_counter_ns() - start
                if i:
                    items[key]["samples_ns"].append(elapsed)
        for key, row in items.items():
            row["mops"] = args.count * workers * 1000 / median(row["samples_ns"])
            print(case, key, round(row["mops"], 2), flush=True)
        (out / case / "results.json").write_text(json.dumps(items, indent=2) + "\n")


if __name__ == "__main__":
    main()
