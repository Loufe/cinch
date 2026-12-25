"""CT-211. Ordered matches on a flag and a more selective machine key."""
from functools import lru_cache

from callback_benchmark import DATA
from bench_shape_sharing import builder as layered_builder

DIRECT = ("direct", "direct4", "direct-hit")
DEEP = ("deep", "sparse", "sparse4", "sparse-renamed", "sparse-hit") + DIRECT
CASES = ("shared", "renamed", "manual", "skew", "adversarial", "chunk4", "nested") + DEEP
DRIVER = DATA / "discriminant-driver.c"
KEYS = 14
MASK = (1 << 64) - 1


def worker(case):
    return "selectrow" if case in ("renamed", "sparse-renamed") else "choose"


def arguments(case):
    return ("flag", "key", "n")


def provider_source():
    return (DATA / "discriminant-provider.cinch").read_text()


def matrix(case):
    # The first guard implies the second. Keys 14 and 15 have no literal
    # row, while guarded True rows can also fall through to wildcards.
    first = "eq-i64 (bit-and-i64 n 192) 0"
    second = "eq-i64 (bit-and-i64 n 64) 0"
    if case == "manual":
        rows = ["choose flag key n = case key of"]
        for k in range(KEYS):
            rows.append(f"  {k} -> if flag then (if {first} then {101+k} else "
                        f"if {second} then {201+k} else 401) else {301+k}")
        rows.append("  _ -> if flag then 401 else 402")
        return "\n".join(rows)
    yes, no = ("(Flag True)", "(Flag False)") if case == "nested" else ("True", "False")
    rows = []
    for k in range(KEYS):
        rows.extend([f"choose {yes} {k} n | {first} = {101+k}",
                     f"choose {yes} {k} n | {second} = {201+k}",
                     f"choose {no} {k} _ = {301+k}"])
    rows.extend([f"choose {yes} _ _ = 401", "choose _ _ _ = 402"])
    return "\n".join(rows)


def deep_matrix(case):
    # The usual miss can return without touching the nested object.
    # Sparse keys cover one to four shapes. The first matching shape
    # also has a guarded override before its unconditional row.
    shapes = ("Wrap (Inner True)", "Wrap (Inner False)", "Wrap Blind", "Vacant")
    direct = case in DIRECT
    rows = ["choose flag key n = case key of"] if direct else []
    for k in range(KEYS):
        if direct:
            rows.append(f"  {k} -> case flag of")
        for j, shape in enumerate(shapes):
            if case != "deep" and j > k % 4:
                break
            result = 101 + 100 * j + k
            if direct:
                answer = str(result)
                if j == 0:
                    answer = f"if eq-i64 (bit-and-i64 n 512) 0 then {501+k} else {result}"
                rows.append(f"    {shape} -> {answer}")
            else:
                pat = f"({shape})" if j < 3 else shape
                if j == 0:
                    rows.append(f"choose {pat} {k} n | eq-i64 (bit-and-i64 n 512) 0 = {501+k}")
                rows.append(f"choose {pat} {k} _ = {result}")
        if direct and k % 4 != 3:
            rows.append("    _ -> 601")
    rows.append("  _ -> 601" if direct else "choose _ _ _ = 601")
    return "\n".join(rows)


def loop(width):
    lines = ["  if eq-i64 n 0 then acc", "  else do"]
    n, acc = "n", "acc"
    for i in range(width):
        read = f"visit {n}"
        fold = f"update {n} {acc}"
        if i:
            read = f"if eq-i64 {n} 0 then 0 else {read}"
            fold = f"if eq-i64 {n} 0 then {acc} else {fold}"
        lines.extend([f"    next{i} <- {read}", f"    let sum{i} = {fold}"])
        n, acc = f"next{i}", f"sum{i}"
    lines.append(f"    loop {n} {acc}")
    return "\n".join(lines)


def source(case):
    if case not in CASES:
        raise ValueError(case)
    if case in DEEP:
        parts = dict(data=(DATA / "discriminant-deep.cinch.in").read_text(),
                     flag_type="Mark", flag="pick-mark n", key="bit-and-i64 n 15" if case.endswith("-hit") else "bit-and-i64 n 127",
                     matrix=deep_matrix(case))
    else:
        flag = "eq-i64 (bit-and-i64 n 16) 0"
        key = "bit-and-i64 n 15"
        if case in ("skew", "adversarial"):
            frequent = 0 if case == "skew" else 15
            key = f"if eq-i64 (bit-and-i64 n 768) 0 then {key} else {frequent}"
        nested = case == "nested"
        parts = dict(data="data Mark | Flag: Bool -> Mark" if nested else "",
                     flag_type="Mark" if nested else "Bool",
                     flag=f"Flag ({flag})" if nested else flag, key=key,
                     matrix=matrix(case))
    parts["loop"] = loop(4 if case.endswith("4") else 1)
    text = (DATA / "discriminant-client.cinch.in").read_text()
    for part, value in parts.items():
        text = text.replace("{{" + part + "}}", value)
    return text.replace("choose", worker(case))


def expected(case, n):
    if case in DEEP:
        key = n & (15 if case.endswith("-hit") else 127)
        shape = (n >> 7) & 3
        if key >= KEYS or (case != "deep" and shape > key % 4):
            return 601
        if shape == 0 and not (n & 512):
            return 501 + key
        return 101 + 100 * shape + key

    key = n & 15
    if n & 768 and case in ("skew", "adversarial"):
        key = 0 if case == "skew" else 15
    if n & 16:
        return 301 + key if key < KEYS else 402
    if key >= KEYS or n & 64:
        return 401
    return (201 if n & 128 else 101) + key


@lru_cache(None)
def checksum(case, count, visits):
    # All selectors and guards depend only on the low ten bits.
    period = [expected(case, n) for n in range(1024)]
    total = 0
    for n in range(count, count - visits, -1):
        total = (total * 33 + period[n & 1023]) & MASK
    return total


def validate(case, count, outputs, stop=0):
    visits = min(count, stop) if stop else count
    return outputs == [checksum(case, count, visits), visits]


def builder(stack, fresh=False, transform=None):
    return layered_builder(stack, fresh, provider_source, transform)
