"""Profile-directed scalar return outlining for canonical Stage 3 worker diamonds.

Input is verified, pre-optimization Stage 3 IR printed by LLVM 20 after
pgo-instr-use. Profiles choose a side, never establish control-flow safety.
"""
import re

REG = r'%[-a-zA-Z$._][-a-zA-Z$._0-9]*'
LABEL = REG[1:]
WORD = rf'i64 (?:{REG}|-?[0-9]+)'
NAME = r'@(?:[-a-zA-Z$._0-9]+|"[^"\\]+")'
HEAD = re.compile(rf'define (?:internal )?i64 @(cinch\.typed\.[-a-zA-Z$._0-9]+)'
                  rf'\((i64 {REG}(?:, i64 {REG})*)\) #(\d+) !prof !(\d+) \{{')
BRANCH = re.compile(rf'  br i1 {REG}, label %({LABEL}), label %({LABEL}), !prof !(\d+)')
PHI = re.compile(rf'  ({REG}) = phi i64 \[ ({REG}), %({LABEL}) \], \[ ({REG}), %({LABEL}) \]')
# Exclude frame references, operand bundles, EH, stack, coroutine and
# nonstandard control flow. Every crossing value must be an i64 parameter.
SAFE = re.compile(rf'  (?:{REG} = call i64 (?!@llvm\.){NAME}\({WORD}(?:, {WORD})*\)'
                  rf'|call void @cinch\.typed\.rc\.(?:dup|drop)\.(?:leaf\.)?obj\({WORD}\)'
                  rf'|{REG} = inttoptr i64 {REG} to ptr'
                  rf'|{REG} = getelementptr i64, ptr {REG}, i64 \d+'
                  rf'|{REG} = load i64, ptr {REG}, align 8(?:, !tbaa !\d+)?)')


def plan(lines, weights, params, limit):
    blocks = {}
    for i, line in enumerate(lines):
        if label := re.fullmatch(rf'({LABEL}):(?: +; preds = .*)?', line):
            blocks[label[1]] = []
        elif line:
            if not blocks:
                return
            blocks[next(reversed(blocks))].append(i)
    if len(blocks) != 4 or not blocks.get('entry'):
        return
    edge = BRANCH.fullmatch(lines[blocks['entry'][-1]])
    if not edge or edge[3] not in weights or len({'entry', edge[1], edge[2]}) != 3:
        return
    left, right = weights[edge[3]]
    if left + right < 1024 or min(left, right) * 32 > left + right:
        return
    cold = edge[1] if left < right else edge[2]
    arms = (edge[1], edge[2])
    if not all(blocks.get(b) for b in arms):
        return
    join, = blocks.keys() - {'entry', *arms}
    if len(blocks[join]) != 2 or any(lines[blocks[b][-1]] != f'  br label %{join}' for b in arms):
        return
    phi, ret = (lines[i] for i in blocks[join])
    merge = PHI.fullmatch(phi)
    if not merge or {merge[3], merge[5]} != set(arms) or ret != f'  ret i64 {merge[1]}':
        return
    result = merge[2] if merge[3] == cold else merge[4]
    body = blocks[cold][:-1]
    if sum(' = call ' in lines[i] for i in body) < 8:
        return
    defined, live = set(), set()
    for i in body:
        line = lines[i]
        if not SAFE.fullmatch(line):
            return
        dest, sep, rhs = line.partition(' = ')
        live.update(set(re.findall(REG, rhs if sep else line)) - defined)
        if sep:
            defined.add(dest.strip())
    if result not in defined or not live.issubset(params) or len(live) > limit:
        return
    # Valid SSA plus the single merge/return excludes uses on the other arm.
    return body, result, [p for p in params if p in live]


def outline(ir, limit=6):
    if '%"' in ir or 'blockaddress(' in ir:
        return ir
    weights = {k: (int(l), int(r)) for k, l, r in re.findall(
        r'^!(\d+) = !\{!"branch_weights", i32 (\d+), i32 (\d+)\}$', ir, re.M)}
    attrs = dict(re.findall(r'^attributes #(\d+) = \{ ([^{}]+) \}$', ir, re.M))
    lines = ir.splitlines()
    helpers = []
    for i, line in enumerate(lines):
        head = HEAD.fullmatch(line)
        if not head:
            continue
        name, args, group, _ = head.groups()
        helper = f'@{name}.cold.1'
        if helper in ir or set(attrs.get(group, 'unknown').split()) - {'inlinehint', 'noinline', 'hot'}:
            continue
        end = lines.index('}', i + 1)
        decision = plan(lines[i + 1:end], weights, re.findall(REG, args), limit)
        if decision is None:
            continue
        indices, result, live = decision
        body = [i + 1 + j for j in indices]
        signature = ', '.join('i64 ' + p for p in live)
        helpers.extend([f'define internal i64 {helper}({signature}) cold noinline uwtable {{',
                        'entry:', *(lines[j] for j in body), f'  ret i64 {result}', '}'])
        lines[i] = line.replace(') #', ') uwtable #')
        for j in body:
            lines[j] = ''
        lines[body[0]] = f'  {result} = call i64 {helper}({signature})'
    return '\n'.join(lines + helpers) + '\n' if helpers else ir
