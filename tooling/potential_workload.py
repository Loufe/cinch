"""CT-196. Binary expansion with two independently detectable fault injections."""
from functools import lru_cache

from bench_shape_sharing import builder as layered_builder
from callback_benchmark import DATA

CASES = ("branch", "renamed", "sparse", "wrong", "hidden", "producer")
COUNT = "POTENTIAL_COUNT"
DRIVER = DATA / "potential-driver.c"


def provider_source():
    return (DATA / "potential-provider.cinch").read_text()


def builder(stack, fresh=False):
    return layered_builder(stack, fresh, provider_source)


def coefficients(case):
    # A branch pays its own local constructors plus one extra base case
    # because it has two recursive children. The empty tree pays the base.
    return {"sparse": (1, 0), "hidden": (3, 1), "producer": (0, 0)}.get(case, (2, 1))


def source(case, potential=None):
    if case not in CASES:
        raise ValueError(case)
    template = (DATA / "potential-client.cinch.in").read_text()
    if case == "producer":
        workers = """#[noinline]
score: Tree -> I64
score tree = case tree of
  Empty -> 1
  Split left key right -> combine (score left) key 1 (score right)"""
        return template.replace("{{workers}}", workers).replace("{{input}}", "tree")
    sparse = case == "sparse"
    hidden = case == "hidden"
    tag = 2 if case == "wrong" else 1
    branch = f"Join key {tag} (expand left) (expand right)"
    replacements = dict(
        field="" if sparse else ": I64 -> Frame",
        end="End" if sparse else "End 1",
        leaf="End -> 1" if sparse else "End word -> word",
        wrapper="\n  | Wrapper: Frame -> Frame" if hidden else "",
        branch=f"Wrapper ({branch})" if hidden else branch,
        unwrap="\n  Wrapper child -> score child" if hidden else "",
        annotation="" if potential is None else '#[alloc("potential(%d,%d)")]\n' % potential,
    )
    workers = (DATA / "potential-frames.cinch.in").read_text()
    for key, value in replacements.items():
        workers = workers.replace("{{" + key + "}}", value)
    text = template.replace("{{workers}}", workers).replace("{{input}}", "(expand tree)")
    if case == "renamed":
        text = text.replace("expand", "compile").replace("Frame", "Plan").replace("Join", "Merge")
    return text


@lru_cache(None)
def checksum(n, tag=1):
    if not n:
        return 1
    left = n // 2
    right = n - left - 1
    return (((checksum(left, tag) * 33 + n) * 37 + tag) * 41 + checksum(right, tag)) % (1 << 64)


def validate(case, count, outputs):
    return outputs == [checksum(count, 2 if case == "wrong" else 1)]
