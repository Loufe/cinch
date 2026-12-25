"""CT-212. A consumer chooses a scalar or four-lane fold over one source."""
from callback_benchmark import DATA, ROOT
from bench_shape_sharing import builder as layered_builder

RUNNERS = ("scalar", "chunk4", "renamed", "manual", "pull", "straight", "lanes", "opaque")
CASES = tuple(name + suffix for suffix in ("", "-filter") for name in RUNNERS)


def provider_source():
    return (DATA / "bundle-provider.cinch").read_text()


def source(case):
    if case not in CASES:
        raise ValueError(case)
    name = case.removesuffix("-filter")
    filtered = name != case
    selector = select = ""
    if name == "manual":
        implementation = (DATA / "bundle-manual.cinch").read_text()
        call = "walk 0 count"
    elif name == "pull":
        # The bootstrap base omits stream/fold. Compile the actual pull
        # definition from the checked-out standard library in the client.
        library = (ROOT / "packages/stdlib/stream/fold.cinch").read_text()
        start = library.index("#[diverges]\npull:")
        implementation = library[start:library.index("\n\n", start)]
        call = "pull next accept 0 count"
    else:
        implementation = (DATA / "bundle-runners.cinch").read_text()
        # Direct controls isolate the cost of selecting the same runner
        # through a bundle from the cost of the runner itself.
        if name in ("straight", "lanes"):
            runner = "scalar" if name == "straight" else "four"
            call = f"{runner} accept 0 count"
        else:
            demand = "Single" if name == "scalar" else "Grouped"
            if name == "opaque":
                selector = 'foreign import ccall "bundle_grouped" grouped: [IO] I64\n'
                select = "  choice <- grouped\n"
                demand = "(if eq-i64 choice 0 then Single else Grouped)"
            call = f"consume {demand} (Bundle scalar four) count"
    parts = dict(selector=selector, select=select,
                 begin="bundle_start_filter" if filtered else "bundle_start",
                 keep="not (eq-i64 (bit-and-i64 x 3) 0)" if filtered else "True",
                 implementation=implementation + "\n", run=call)
    text = (DATA / "bundle-client.cinch.in").read_text()
    for key, value in parts.items():
        text = text.replace("{{" + key + "}}", value)
    if name == "renamed":
        text = text.replace("Bundle", "Routes").replace("four", "stride")
        text = text.replace("lane", "advance").replace("consume", "drive")
    return text


def builder(stack, fresh=False, transform=None):
    return layered_builder(stack, fresh, provider_source, transform)
