"""CT-209. One factory, immediate and escaping uses, and a source-removed provider.

The alternate and cold paths intentionally return the same sum. Their distinct
allocation counts expose whether the local projection or provider path ran.
"""
from functools import lru_cache

from callback_benchmark import DATA
from bench_shape_sharing import builder as layered_builder

CASES = ("shared", "renamed", "unknown", "manual", "inverted", "double")


def provider_source():
    return (DATA / "memory-provider.cinch").read_text()


def source(case):
    text = (DATA / "memory-client.cinch.in").read_text()
    immediate = "let p = factory n in wrapping-add-i64 p.first p.third"
    if case == "unknown":
        immediate = ("case supply n of\n"
                     "  (indirect, x) -> let p = indirect x in wrapping-add-i64 p.first p.third")
    elif case == "manual":
        immediate = "wrapping-add-i64 n (wrapping-mul-i64 n 3)"
    elif case not in CASES:
        raise ValueError(case)
    secondary = ""
    if case == "inverted":
        choice = "if eq-i64 (bit-and-i64 n 63) 0 then hot n else cold n"
    elif case == "double":
        secondary = """#[noinline]
alternate: I64 -> I64
alternate n = let p = factory n in wrapping-add-i64 p.second p.fourth
"""
        choice = ("if eq-i64 (bit-and-i64 n 127) 0 then cold n "
                  "else if eq-i64 (bit-and-i64 n 63) 0 then alternate n else hot n")
    else:
        choice = "if eq-i64 (bit-and-i64 n 63) 0 then cold n else hot n"
    text = text.replace("{{immediate}}", immediate).replace("{{choice}}", choice)
    text = text.replace("{{secondary}}", secondary)
    if case == "renamed":
        text = text.replace("factory", "assemble").replace("hot", "inspect").replace("cold", "archive")
    return text


@lru_cache(None)
def checksum(count, inverted):
    total = 0
    for n in range(count, 0, -1):
        value = n * 4 if bool(n & 63) != inverted else n * 2 + 10
        total = (total * 33 + value) & ((1 << 64) - 1)
    return total


def validate(case, count, outputs):
    return outputs == [checksum(count, case == "inverted"), 0]


def builder(stack, fresh=False, transform=None):
    return layered_builder(stack, fresh, provider_source, transform)
