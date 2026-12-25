"""CT-209. Profile then specialize direct calls in unoptimized Stage 3 LLVM.

This deliberately recognizes only a closed fragment of compiler output.
Never use with arbitrary external LLVM. Profile data controls profitability
only. A stale or incomplete profile produces the original module verbatim.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
import hashlib
from pathlib import Path
import re

REG = r'%[A-Za-z_.$][-A-Za-z0-9_.$]*'
VALUE = rf'(?:{REG}|-?[0-9]+)'
NAME = r'@"cinch\.typed\.[^"\\]+"'
ARGS = rf'i64 {VALUE}(?:, i64 {VALUE})*'
HEADER = re.compile(rf'define (?:internal |private )?i64 ({NAME})\(({ARGS})\)(?: noinline)? \{{')
CALL = re.compile(rf'  ({REG}) = call i64 ({NAME})\(({ARGS})\)')
ALLOC = re.compile(rf'  ({REG}) = call ptr @cinch\.typed\.alloc\.ctor(?:\.(8|16|24))?\((?:i64 (\d+), )?i64 (\d+)\)')
GEP = re.compile(rf'  ({REG}) = getelementptr i64, ptr ({REG}), i64 (\d+)')
STORE = re.compile(rf'  store i64 ({VALUE}), ptr ({REG}), align 8(?:, !tbaa !\d+)?')
LOAD = re.compile(rf'  ({REG}) = load i64, ptr ({REG}), align 8(?:, !tbaa !\d+)?')
CAST = re.compile(rf'  ({REG}) = inttoptr i64 ({REG}) to ptr')
RETURN = re.compile(rf'  ({REG}) = ptrtoint ptr ({REG}) to i64')
DROP = re.compile(rf'  call void @cinch\.typed\.rc\.drop\.(?:leaf\.)?obj\(i64 ({REG})\)')
PREFIX = '__cinch_memory_'
LIMIT = 4096


@dataclass(frozen=True)
class Factory:
    name: str
    args: str
    prefix: tuple
    values: tuple


@dataclass(frozen=True)
class Site:
    caller: str
    factory: Factory
    call: int
    drop: int | None
    # Lines to erase, and loads to replace with extracts.
    erase: tuple = ()
    loads: tuple = ()

    @property
    def local(self):
        return self.drop is not None

    @property
    def size(self):
        return 8 * len(self.factory.values)


def functions(lines):
    for i, line in enumerate(lines):
        match = HEADER.fullmatch(line)
        if match and i + 1 < len(lines) and lines[i + 1] == "entry:":
            try:
                end = lines.index("}", i + 2)
            except ValueError:
                return
            yield (*match.groups(), i + 2, end)


def factory(name, args, body):
    # All arguments and prefix calls survive in their original order.
    # After allocation allow only exact stores into distinct raw words.
    for i, line in enumerate(body):
        match = ALLOC.fullmatch(line)
        if match:
            break
        if not CALL.fullmatch(line):
            return
    else:
        return
    root, fixed, dynamic, shape = match.groups()
    if bool(fixed) == bool(dynamic) or int(shape) >= 255:
        return
    size = int(fixed or dynamic)
    if not 8 <= size <= 128 or size % 8 or len(body) < i + 4:
        return
    slots = {root: 0}
    fields = {}
    for line in body[i + 1:-2]:
        if m := GEP.fullmatch(line):
            dest, ptr, offset = m.groups()
            if ptr != root or int(offset) >= size // 8:
                return
            slots[dest] = int(offset)
        elif m := STORE.fullmatch(line):
            value, ptr = m.groups()
            if ptr not in slots or slots[ptr] in fields:
                return
            fields[slots[ptr]] = value
        else:
            return
    cast = RETURN.fullmatch(body[-2])
    if (len(fields) == size // 8 and cast and cast[2] == root
            and body[-1] == f'  ret i64 {cast[1]}'):
        return Factory(name, args, tuple(body[:i]), tuple(fields[j] for j in range(len(fields))))


def consumer(lines, site, word, end, uses):
    # The entire use graph must close in this block before its only drop.
    # Compare against a whole-function census, including all successor blocks.
    seen = Counter({word: 1})
    slots, erase, loads = {}, [], []
    for j in range(site.call + 1, end):
        line = lines[j]
        if m := CAST.fullmatch(line):
            if m[2] != word:
                return site
            slots[m[1]] = 0
        elif m := GEP.fullmatch(line):
            if m[2] not in slots:
                return site
            slots[m[1]] = slots[m[2]] + int(m[3])
            if slots[m[1]] >= len(site.factory.values):
                return site
        elif m := LOAD.fullmatch(line):
            if m[2] not in slots:
                return site
            loads.append((j, m[1], slots[m[2]]))
        elif m := DROP.fullmatch(line):
            if m[1] != word or not loads:
                return site
            seen[word] += 1
            if any(seen[x] != uses[x] for x in (word, *slots)):
                return site
            return Site(site.caller, site.factory, site.call, j, tuple(erase), tuple(loads))
        elif CALL.fullmatch(line):
            # Leave unrelated calls untouched. Any alias passed to one
            # increases its census without increasing the recognized uses.
            continue
        else:
            return site
        seen.update(re.findall(REG, line))
        erase.append(j)
    return site


def analyze(ir):
    if PREFIX in ir or '%"' in ir:
        return []
    lines = ir.splitlines()
    funcs = list(functions(lines))
    factories = {name: f for name, args, start, end in funcs
                 if (f := factory(name, args, lines[start:end]))}
    sites = []
    for caller, _, start, end in funcs:
        uses = None
        for i in range(start, end):
            m = CALL.fullmatch(lines[i])
            if not m or m[2] not in factories:
                continue
            if uses is None:
                uses = Counter(re.findall(REG, '\n'.join(lines[start:end])))
            sites.append(consumer(lines, Site(caller, factories[m[2]], i, None), m[1], end, uses))
            if len(sites) > LIMIT:
                return []
    return sites


def identity(ir, providers=()):
    digest = hashlib.sha256(ir.encode()).digest()
    for path in providers:
        digest = hashlib.sha256(digest + hashlib.sha256(path.read_bytes()).digest()).digest()
    return 'cinch-memory-v1 ' + digest.hex()


def instrument(ir):
    sites = analyze(ir)
    if not sites:
        return ir
    lines = ir.splitlines()
    size = 2 * len(sites)
    for i, site in enumerate(sites):
        for slot, pos in enumerate((site.call, site.drop), i * 2):
            if pos is not None:
                lines[pos] += (f'\n  %{PREFIX}{slot} = atomicrmw add ptr getelementptr '
                               f'([{size} x i64], ptr @{PREFIX}counts, i64 0, i64 {slot}), '
                               'i64 1 monotonic, align 8')
    lines.append(f'@{PREFIX}counts = global [{size} x i64] zeroinitializer, align 8')
    return '\n'.join(lines) + '\n'


def counters(ir, providers=()):
    """Emit the matching shutdown writer. No allocation or I/O on the hot path."""
    count = len(analyze(ir))
    return f'''#include <inttypes.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
extern _Atomic uint64_t {PREFIX}counts[];
__attribute__((destructor)) static void save(void) {{
    const char *path = getenv("CINCH_MEMORY_PROFILE");
    if (!path) return;
    FILE *f = fopen(path, "w");
    if (!f) abort();
    fprintf(f, "{identity(ir, providers)}\\n");
    for (unsigned i = 0; i < {count}; i++)
        fprintf(f, "%u %" PRIu64 " %" PRIu64 "\\n", i,
                atomic_load(&{PREFIX}counts[2*i]), atomic_load(&{PREFIX}counts[2*i+1]));
    if (fclose(f)) abort();
}}
'''


def read_profile(ir, sites, profile, providers=()):
    if not profile or len(profile) > 128 + len(sites) * 64:
        return None
    rows = profile.splitlines()
    if len(rows) != len(sites) + 1 or rows[0] != identity(ir, providers):
        return None
    counts = []
    for i, (site, row) in enumerate(zip(sites, rows[1:])):
        if not re.fullmatch(r'[0-9]{1,5} [0-9]{1,20} [0-9]{1,20}', row):
            return None
        index, calls, drops = map(int, row.split())
        if index != i or calls >= 2**64 or drops != (calls if site.local else 0):
            return None
        counts.append(calls)
    return counts


def specialize(ir, profile=None, *, static=False, providers=()):
    sites = analyze(ir)
    counts = read_profile(ir, sites, profile, providers)
    if not static and counts is None:
        return ir
    totals = Counter()
    if counts:
        for site, calls in zip(sites, counts):
            totals[site.factory.name] += calls
    lines = ir.splitlines()
    clones = {}
    for i, site in enumerate(sites):
        if not site.local:
            continue
        f = site.factory
        # Require at least 256 observations and one eighth of the factory.
        if not static and (counts[i] < 256 or counts[i] * 8 < totals[f.name]):
            continue
        fields = tuple(sorted({offset for _, _, offset in site.loads}))
        if len(fields) > 2:
            continue
        ty = 'i64' if len(fields) == 1 else '{ i64, i64 }'
        key = (f.name, fields)
        if key not in clones:
            symbol = f'@{PREFIX}worker_{len(clones)}'
            clones[key] = symbol
            lines.extend([f'define internal {ty} {symbol}({f.args}) noinline {{', 'entry:', *f.prefix])
            if len(fields) == 1:
                result = f.values[fields[0]]
            else:
                lines.append(f'  %pair0.{PREFIX} = insertvalue {ty} poison, i64 {f.values[fields[0]]}, 0')
                result = '%pair1.' + PREFIX
                lines.append(f'  {result} = insertvalue {ty} %pair0.{PREFIX}, i64 {f.values[fields[1]]}, 1')
            lines.extend([f'  ret {ty} {result}', '}'])
        word, _, args = CALL.fullmatch(lines[site.call]).groups()
        lines[site.call] = f'  {word} = call {ty} {clones[key]}({args})'
        for j in (*site.erase, site.drop):
            lines[j] = ''
        for j, dest, offset in site.loads:
            lines[j] = (f'  {dest} = add i64 {word}, 0' if len(fields) == 1 else
                        f'  {dest} = extractvalue {ty} {word}, {fields.index(offset)}')
    return '\n'.join(lines) + '\n' if clones else ir


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=['instrument', 'use', 'static', 'report'])
    parser.add_argument('source', type=Path)
    parser.add_argument('--profile', type=Path)
    parser.add_argument('-o', '--output', type=Path)
    parser.add_argument('--provider', type=Path, action='append', default=[],
                        help='bind to each provider layer and object in order (repeatable)')
    args = parser.parse_args()
    ir = args.source.read_bytes().decode()
    profile = None
    if args.profile and args.profile.is_file():
        with args.profile.open('rb') as stream:
            profile = stream.read(128 + 64 * LIMIT + 1).decode(errors='replace')
    if args.mode == 'report':
        sites = analyze(ir)
        counts = read_profile(ir, sites, profile, args.provider)
        for i, site in enumerate(sites):
            print(i, site.caller, site.factory.name, site.size, 'local' if site.local else 'unknown',
                  counts[i] if counts else 'unprofiled')
        return
    if not args.output:
        parser.error('specify --output')
    if args.mode == 'instrument':
        args.output.with_suffix('.c').write_text(counters(ir, args.provider))
        result = instrument(ir)
    else:
        result = specialize(ir, profile, static=args.mode == 'static', providers=args.provider)
    args.output.write_text(result)


if __name__ == '__main__':
    main()
