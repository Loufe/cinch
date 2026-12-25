"""CT-210. Exercise a large fallback behind a cheap hot branch."""
from functools import lru_cache

from callback_benchmark import DATA
from bench_shape_sharing import builder as layered_builder

CASES = ("shared", "renamed", "unknown", "inverted", "pressure")
GROUPS = ("cluster", "burst")
CLUSTER = 160
ROUNDS = 16
INPUTS = 8
MASK = (1 << 64) - 1


def provider_source():
    return (DATA / "cold-provider.cinch").read_text()


def source(case):
    if case in GROUPS:
        return cluster(case == "burst")
    if case not in CASES:
        raise ValueError(case)
    params = ["n"]
    args = ["n"]
    if case == "pressure":
        # Separate live-ins at the step boundary, including stack arguments.
        for i in range(1, INPUTS + 1):
            params.append(f"salt{i}")
            args.append(f"(wrapping-add-i64 acc {i})")

    # Each call depends on the preceding result. Distinct salts make the
    # order observable even though the provider is separately compiled.
    chain = []
    previous = "n"
    if case == "unknown":
        chain.append("let (indirect, seed) = supply n in")
        previous = "seed"
    for i in range(1, ROUNDS + 1):
        salt = params[i] if i < len(params) else str(i)
        op = "indirect" if case == "unknown" and i == 1 else "mix"
        chain.append(f"let x{i} = {op} {previous} {salt} in")
        previous = f"x{i}"
    cold = "\n    ".join([*chain, previous])
    hot = "wrapping-add-i64 n 7"
    yes, no = (hot, cold) if case == "inverted" else (cold, hot)
    text = (DATA / "cold-client.cinch.in").read_text()
    text = text.replace("{{signature}}", "I64 -> " * len(params) + "I64")
    text = text.replace("{{params}}", " ".join(params)).replace("{{arguments}}", " ".join(args))
    text = text.replace("{{yes}}", yes).replace("{{no}}", no)
    return text.replace("step", "advance") if case == "renamed" else text


def cluster(burst):
    """Exceed a 32 KiB L1I with distinct fallbacks with staggered or simultaneous misses."""
    header, rest = source("shared").split("#[noinline]", 1)
    worker, main = rest.split("#[diverges]", 1)
    workers = []
    terms = []
    for i in range(CLUSTER):
        name = f"probe{i}"
        workers.append("#[noinline]" + worker.replace("step", name).replace(
            f"mix x{ROUNDS-1} {ROUNDS}", f"mix x{ROUNDS-1} {ROUNDS+i}"))
        terms.append(f"({name} n)" if burst else f"({name} (wrapping-add-i64 n {i}))")
    while len(terms) > 1:
        terms = [f"(wrapping-add-i64 {terms[i]} {terms[i+1]})"
                 if i+1 < len(terms) else terms[i] for i in range(0, len(terms), 2)]
    return header + "".join(workers) + "#[diverges]" + main.replace("step n", terms[0])


def cluster_sum(n):
    # Closed form for all common results, then correct the rare ones.
    value = CLUSTER * (n + 7) + CLUSTER * (CLUSTER - 1) // 2
    for i in range((-n) % 64, CLUSTER, 64):
        cold = n + i
        for salt in range(1, ROUNDS + 1):
            cold = (33 * cold + salt) & MASK
        value += cold + i - (n + i + 7)
    return value


@lru_cache(None)
def checksum(case, count):
    total = 0
    for n in range(count, 0, -1):
        if case == "burst":
            value = n + 7
            if n % 64 == 0:
                value = n
                for salt in range(1, ROUNDS + 1):
                    value = (33 * value + salt) & MASK
            correction = CLUSTER * (CLUSTER - 1) // 2 if n % 64 == 0 else 0
            total = (total * 33 + CLUSTER * value + correction) & MASK
            continue
        if case == "cluster":
            total = (total * 33 + cluster_sum(n)) & MASK
            continue
        value = n + 7
        if bool(n & 63) == (case == "inverted"):
            value = n
            for i in range(1, ROUNDS + 1):
                factor = 37 if case == "unknown" and i == 1 else 33
                salt = total + i if case == "pressure" and i <= INPUTS else i
                value = (value * factor + salt) & MASK
        total = (total * 33 + value) & MASK
    return total


def validate(case, count, outputs):
    return outputs == [checksum(case, count), 0]


def builder(stack, fresh=False, transform=None):
    return layered_builder(stack, fresh, provider_source, transform)
