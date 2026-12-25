"""CT-210 linked code size, short-path stack traffic and .eh_frame ranges.

x86-64 ELF, LLVM 20 AT&T syntax. The short path is a static CFG estimate,
not a measured execution path. Explicit stack writes/reads are proxies for
spills/reloads and include local variables and outgoing stack arguments.
Push/pop counts are separate. Stack depth excludes the return address,
red zone and callee frames. FDE coverage checks PC ranges, not CFI semantics.
"""
from dataclasses import dataclass
import heapq
import re

from callback_benchmark import run


@dataclass(frozen=True)
class Instruction:
    address: int
    size: int
    op: str
    args: str


def _symbols(work, filename):
    output = run(work, "llvm-nm", "-S", "--defined-only", filename).stdout
    return {name: (int(addr, 16), int(size, 16)) for addr, size, name in re.findall(
        r"^([0-9a-f]+)\s+([0-9a-f]+)\s+[TtWw]\s+(.+)$", output, re.M)}


def _coverage(start, end, fdes):
    # Use half-open PC intervals. A range that just covers entry is insufficient.
    cursor = start
    ranges = []
    for lo, hi in sorted(fdes):
        if hi <= start or lo >= end:
            continue
        ranges.append([lo, hi])
        if lo <= cursor:
            cursor = max(cursor, hi)
    return dict(fde_covered=cursor >= end, fde_ranges=ranges)


def _disassemble(work, start, end):
    output = run(work, "llvm-objdump", "-d", f"--start-address={start:#x}",
                 f"--stop-address={end:#x}", "bench").stdout
    if "file format elf64-x86-64" not in output:
        raise ValueError("short-path analysis requires x86-64 ELF")
    code = {}
    cursor = start
    for line in output.splitlines():
        match = re.match(r"^\s*([0-9a-f]+):\s+((?:[0-9a-f]{2}\s+)+)(\S+)\s*(.*)", line)
        if not match:
            continue
        pc, raw, op, args = match.groups()
        ins = Instruction(int(pc, 16), len(raw.split()), op, args)
        if ins.address != cursor or op == "<unknown>":
            raise ValueError(f"incomplete disassembly at {cursor:#x}: {line}")
        code[cursor] = ins
        cursor += ins.size
    if cursor != end:
        raise ValueError(f"disassembly stopped at {cursor:#x}, expected {end:#x}")
    return code


def _short_path(code, start, end, helpers):
    """Minimize helper transfers, other calls and finally instruction count."""
    queue = [((0, 0, 0), start, None)]
    parent = {}
    while queue:
        cost, pc, prev = heapq.heappop(queue)
        if pc in parent:
            continue
        parent[pc] = prev
        if pc == end:
            path = []
            while prev is not None:
                path.append(code[prev])
                prev = parent[prev]
            return path[::-1]
        ins = code[pc]
        op = ins.op
        fallthrough = pc + ins.size
        target = re.match(r"0x[0-9a-f]+", ins.args)
        dest = int(target[0], 16) if target else None
        edges = []
        if op.startswith("ret"):
            edges.append((end, False, False))
        elif op.startswith(("j", "loop")):
            if dest is None:
                raise ValueError(f"unresolved indirect jump at {pc:#x}")
            external = not start <= dest < end
            edges.append((end if external else dest, external, dest in helpers))
            if not op.startswith("jmp"):
                edges.append((fallthrough, False, False))
        elif op not in ("ud2", "int3", "hlt"):
            call = op.startswith("call")
            edges.append((fallthrough, call, call and dest in helpers))
        for nxt, call, cold in edges:
            if nxt != end and nxt not in code:
                raise ValueError(f"branch into undecoded instruction at {nxt:#x}")
            score = (cost[0] + cold, cost[1] + call, cost[2] + 1)
            heapq.heappush(queue, (score, nxt, pc))
    raise ValueError("no returning short path")


def _stack(path, start):
    depth = peak = pushes = pops = spills = reloads = calls = 0
    known = True
    frame = None
    for ins in path:
        op, args = ins.op, ins.args
        src, _, dst = args.rpartition(", ")
        if op.startswith("call"):
            calls += 1
        if op.startswith("push"):
            pushes += 1
            depth += 8
        elif op.startswith("pop"):
            pops += 1
            depth -= 8
        elif op.startswith("leave") and frame is not None:
            depth = frame - 8
            pops += 1
        elif op == "movq" and args == "%rsp, %rbp":
            frame = depth
        elif dst == "%rsp" and op not in ("cmpq", "testq"):
            if op in ("addq", "subq") and src.startswith("$"):
                depth += int(src[1:], 0) * (1 if op == "subq" else -1)
            elif op == "movq" and src == "%rbp" and frame is not None:
                depth = frame
            else:
                known = False
        peak = max(peak, depth)
        if op.startswith(("lea", "nop", "push", "pop")):
            continue
        slot = r"\(%r(?:sp|bp)(?:,|\))" if frame is not None else r"\(%rsp(?:,|\))"
        if re.search(slot, src):
            reloads += 1
        elif re.search(slot, dst):
            read_only = op.startswith(("cmp", "test", "call", "jmp", "bt"))
            spills += int(not read_only)
            reloads += int(not op.startswith(("mov", "vmov", "set")))
    return dict(method="short path", instructions=len(path), bytes=sum(i.size for i in path),
                stack_bytes=peak if known else None, pushes=pushes, pops=pops,
                spills=spills, reloads=reloads, calls=calls,
                path=[i.address - start for i in path])


def inspect(work, symbol):
    """Read bench and bench.o. Sizes are symbol extents excluding alignment."""
    linked = _symbols(work, "bench")
    obj = _symbols(work, "bench.o") if (work / "bench.o").is_file() else {}
    if symbol not in linked:
        raise ValueError(f"missing linked worker {symbol}")
    frames = run(work, "llvm-dwarfdump", "--eh-frame", "bench").stdout
    eh = frames.partition(".eh_frame contents:")[2]
    fdes = [(int(a, 16), int(b, 16)) for a, b in re.findall(
        r"\bFDE\b.*?pc=([0-9a-f]+)\.\.\.([0-9a-f]+)", eh)]

    def describe(name):
        address, size = linked[name]
        if not size:
            raise ValueError(f"missing size for {name}")
        return dict(symbol=name, address=address, text_bytes=size,
                    object_text_bytes=obj[name][1] if name in obj else None,
                    **_coverage(address, address + size, fdes))

    worker = describe(symbol)
    helpers = [describe(n) for n in sorted(linked)
               if re.fullmatch(re.escape(symbol) + r"\.cold(?:\.\d+)*", n)]
    cold_bytes = sum(h["text_bytes"] for h in helpers)
    start, size = linked[symbol]
    code = _disassemble(work, start, start + size)
    path = _short_path(code, start, start + size, {h["address"] for h in helpers})
    return dict(**worker, helpers=helpers, cold_bytes=cold_bytes, total_bytes=size + cold_bytes,
                all_fde_covered=all(r["fde_covered"] for r in [worker, *helpers]),
                hot=_stack(path, start))
