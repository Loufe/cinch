"""CT-213. Checked little-endian word transforms over exact-length buffers."""
import re

from callback_benchmark import DATA, ROOT
from bench_shape_sharing import builder as layered_builder

CASES = ("scalar", "adjacent", "manual", "renamed", "local", "opaque", "interleaved",
         "permuted-loads", "permuted-stores", "separate")


def provider_source():
    return (DATA / "lane-provider.cinch").read_text()


def kernel(manual, case):
    width = 16 if manual else 4
    lines = ["#[noinline]", "#[diverges]",
             f"kernel: (lim + {width} <= len-i64 x, lim + {width} <= len-i64 y, lim + {width} <= len-i64 out)",
             "  => (x: Bytes) -> (y: Bytes) -> (out: Bytes) -> (lim: I64) -> I64 -> I64 -> I64",
             "kernel x y out lim i end =",
             "  if lt-i64 (wrapping-sub-i64 end i) 16 then i else"]
    indices = ["i"] if manual else ["i", "p", "q", "r"]
    for k, idx in enumerate(indices[1:], 1):
        lines.append(f"  let {idx} = wrapping-add-i64 i {4*k} in")
    checks = [f"0 <= {idx} && {idx} <= lim" for idx in indices]
    lines.append("  if " + " && ".join(checks) + " then")
    if manual:
        lines.extend(["    let a = load-u128-at x i in", "    let b = load-u128-at y i in",
                      "    let v = simd-u32x4-add (simd-u32x4-mul a (simd-u32x4-splat 3)) b in",
                      "    let _ = store-u128-at out i v in"])
    else:
        # Break contiguity on just one side. Moving the binding with its
        # address preserves the oracle, while widening by position would
        # swap two results. Keep the opposite side in its usual order.
        permuted = ["i", "q", "p", "r"]
        buffers = (("a", "x"), ("b", "y"))
        if case == "separate":
            reads = [(var, buf, idx) for var, buf in buffers for idx in indices]
        else:
            order = permuted if case == "permuted-loads" else indices
            reads = [(var, buf, idx) for idx in order for var, buf in buffers]
        for var, buf, idx in reads:
            lines.append(f"    let {var}{idx} = load-le32-at {buf} {idx} in")
        for idx in indices:
            lines.append(f"    let v{idx} = wrapping-add-u32 (wrapping-mul-u32 a{idx} 3) b{idx} in")
        for idx in (permuted if case == "permuted-stores" else indices):
            lines.append(f"    let _ = store-le32-at out {idx} v{idx} in")
    lines.extend(["    kernel x y out lim (wrapping-add-i64 i 16) end", "  else -1"])
    return "\n".join(lines)


def interleaved_kernel():
    # Keep the same four word operations, but make each store visible to
    # subsequent loads. With out == x and delta == 4 this is a recurrence.
    lines = ["#[noinline]", "#[diverges]",
             "kernel: (lim + 4 <= len-i64 x, lim + 4 <= len-i64 y, last + 4 <= len-i64 out)",
             "  => (x: Bytes) -> (y: Bytes) -> (out: Bytes) -> (lim: I64) -> (last: I64) -> I64 -> I64 -> I64 -> I64",
             "kernel x y out lim last i delta end =",
             "  if lt-i64 (wrapping-sub-i64 end i) 16 then i else"]
    indices = ["i", "p", "q", "r"]
    for k, idx in enumerate(indices[1:], 1):
        lines.append(f"  let {idx} = wrapping-add-i64 i {4*k} in")
    checks = []
    for idx in indices:
        lines.append(f"  let j{idx} = wrapping-add-i64 {idx} delta in")
        checks.extend([f"0 <= {idx} && {idx} <= lim", f"0 <= j{idx} && j{idx} <= last"])
    lines.append("  if " + " && ".join(checks) + " then")
    for idx in indices:
        lines.extend([f"    let a{idx} = load-le32-at x {idx} in",
                      f"    let b{idx} = load-le32-at y {idx} in",
                      f"    let v{idx} = wrapping-add-u32 (wrapping-mul-u32 a{idx} 3) b{idx} in",
                      f"    let _ = store-le32-at out j{idx} v{idx} in"])
    lines.extend(["    kernel x y out lim last (wrapping-add-i64 i 16) delta end", "  else -1"])
    return "\n".join(lines)


def pure_worker(case):
    manual = case in ("manual", "local")
    template = (DATA / "lane-run.cinch.in").read_text()
    if case == "interleaved":
        run = """let pos = kernel x y out lim last off delta end in
    tail x y out lim last pos (wrapping-add-i64 pos delta) end"""
        return template.replace("{{kernel}}", interleaved_kernel()).replace("{{run}}", run)
    text = template.replace("{{kernel}}", "" if case == "scalar" else kernel(manual, case))
    run = "tail x y out lim last off off end"
    if case != "scalar":
        width = 16 if manual else 4
        run = f"""if lt-i64 (wrapping-sub-i64 end off) 16 then {run} else
    let bound = wrapping-sub-i64 end {width} in
    if 0 <= bound && {width} <= nx && {width} <= ny && {width} <= nout && from-i64 bound <= from-i64 nx - {width} && from-i64 bound <= from-i64 ny - {width} && from-i64 bound <= from-i64 nout - {width} then
      let pos = kernel x y out bound off end in
      tail x y out lim last pos pos end
    else -1"""
    run = "if eq-i64 delta 4 then tail x y out lim last off (wrapping-add-i64 off 4) end else\n    " + run
    text = text.replace("{{run}}", run)
    return text.replace("kernel", "transform") if case == "renamed" else text


def local_primitives():
    """Use exactly the library ops, but allow inlining in the client object."""
    wide = (ROOT / "packages/stdlib/prim/wide.cinch").read_text()
    ops = re.findall(r"^prim simd-u32x4-(?:splat|add|mul):.*?} justify verify", wide, re.M | re.S)
    if len(ops) != 3:
        raise ValueError("could not extract all three verified U32x4 primitives")
    return "\n\n".join(ops)


def source(case):
    if case not in CASES:
        raise ValueError(case)
    template = (DATA / "lane-client.cinch.in").read_text()
    imports = "import prim/wide (simd-u32x4-splat, simd-u32x4-mul, simd-u32x4-add)"
    full_count = ""
    primitives = ""
    if case == "opaque":
        worker = (DATA / "lane-opaque.cinch").read_text()
        full_count = "\n  total <- full-count"
        execute = ("pos <- observed x y out off (wrapping-add-i64 off delta) "
                   "(wrapping-add-i64 off (wrapping-mul-i64 total 4))")
    else:
        worker = pure_worker(case)
        execute = "let pos = run x y out off delta end"
        if case == "local":
            imports = ""
            primitives = local_primitives() + "\n\n"
    return (template.replace("{{imports}}", imports).replace("{{primitives}}", primitives)
            .replace("{{worker}}", worker.rstrip())
            .replace("{{full_count}}", full_count).replace("{{execute}}", execute))


def builder(stack, fresh=False, transform=None):
    return layered_builder(stack, fresh, provider_source, transform)
