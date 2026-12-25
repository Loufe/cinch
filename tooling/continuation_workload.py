"""CT-214. Suspend and resume two independent simulation streams in order."""
from bench_shape_sharing import builder as layered_builder
from callback_benchmark import DATA, ROOT

CASES = ("scalar", "chunked", "parallel", "renamed", "observed", "rounds")
COUNT = "CONTINUATION_COUNT"
CHUNK = "CONTINUATION_CHUNK"
STOP = "CONTINUATION_STOP"
DEFAULT_CHUNK = 4096
DRIVER = DATA / "continuation-driver.c"


def provider_source():
    return (DATA / "continuation-provider.cinch").read_text()


def loop(case):
    pair = "(advance a ticks, advance b ticks)"
    if case in ("parallel", "renamed"):
        pair = r"parBoth (\() -> advance a ticks) (\() -> advance b ticks)"
    join = " schedule n chunk end next x y"
    if case == "observed":
        join = """ do
      _seen <- visit x y next
      schedule n chunk end next x y"""
    text = (DATA / "continuation-loop.cinch.in").read_text()
    effect = "[IO] " if case == "observed" else ""
    return text.replace("{{effect}}", effect).replace("{{pair}}", pair).replace("{{join}}", join)


def source(case, *, implementation=None, call=None, imports=""):
    """Splice a scheduler in place of the reference loop and its do binding.

    The custom call binds result : Outcome with n, chunk and stop in scope.
    Only the observed schedule invokes visit after joining a pair.
    """
    if implementation is None and call is None:
        if case not in CASES:
            raise ValueError(case)
        if case == "rounds":
            imports = "import data/result (Result, Ok)\nimport effect/parallel as plan"
            implementation = (DATA / "continuation-rounds.cinch").read_text()
            call = "  let result = schedule n chunk (limit n stop)"
        elif case == "scalar":
            implementation = ""
            call = """  let end = limit n stop
  let result = outcome n end (advance 17 end) (advance 91 end)"""
        else:
            implementation = loop(case)
            bind = "result <-" if case == "observed" else "let result ="
            call = f"  {bind} schedule n chunk (limit n stop) 0 17 91"
            if case == "renamed":
                implementation = implementation.replace("schedule", "drive").replace("ticks", "budget")
                call = call.replace("schedule", "drive")
    elif implementation is None or call is None:
        raise ValueError("provide both implementation and call")
    text = (DATA / "continuation-client.cinch.in").read_text()
    return (text.replace("{{imports}}", imports)
            .replace("{{implementation}}", implementation).replace("{{call}}", call))


def rounds_source():
    return (ROOT / "packages/stdlib/effect/parallel.cinch").read_text()


def builder(stack, fresh=False):
    return layered_builder(stack, fresh, provider_source, imports=(("effect/parallel", rounds_source),))


def validate(case, count, outputs, *, stop=0, chunk=DEFAULT_CHUNK):
    if min(count, stop) < 0 or chunk <= 0:
        return False
    done = min(count, stop) if stop else count
    visits = (done + chunk - 1) // chunk if case == "observed" else 0
    # Geometric series modulo 2^64. Retaining a factor of (a - 1) in
    # the modulus permits exact division even though a - 1 is even.
    modulus = 1 << 64
    a = 1664525
    power = pow(a, done, modulus * (a - 1))
    bias = 1013904223 * ((power - 1) // (a - 1))
    left, right = ((seed * power + bias) % modulus for seed in (17, 91))
    return outputs == [left, right, done, int(done < count), visits]
