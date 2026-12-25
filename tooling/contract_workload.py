"""CT-215. Consume a list of consecutive words from a separate provider."""
from bench_shape_sharing import builder as layered_builder
from callback_benchmark import DATA

CASES = ("unique", "retained", "renamed", "manual", "observed", "choice")
COUNT = "CONTRACT_COUNT"
CHUNK = "CONTRACT_CHUNK"
STOP = "CONTRACT_STOP"
SELECT = "CONTRACT_SELECT"
DEFAULT_CHUNK = 4096
DRIVER = DATA / "contract-driver.c"


def provider_source():
    return (DATA / "contract-provider.cinch").read_text()


def builder(stack, fresh=False):
    return layered_builder(stack, fresh, provider_source)


def source(case):
    if case not in CASES:
        raise ValueError(case)
    workers = []
    if case == "observed":
        workers.append((DATA / "contract-observed.cinch").read_text())
        consume = "updated <- observe acc xs"
    else:
        arg = "xs"
        if case != "manual":
            workers.append((DATA / "contract-walk.cinch").read_text())
            arg = "(walk xs)"
        if case == "choice":
            workers.append((DATA / "contract-choice.cinch").read_text())
            arg = "(via (eq-i64 selector 1) xs)"
        value = "(wrapping-add-i64 x 1)" if case == "manual" else "x"
        total = (DATA / "contract-total.cinch.in").read_text()
        workers.append(total.replace("{{value}}", value))
        consume = f"let updated = total acc {arg}"
    # Reading the original after conversion forces the retained alias to survive.
    held = "total prev xs" if case == "retained" else "prev"
    consume += f"\n    let held = {held}"
    more = "contract_observed_next" if case == "observed" else "contract_next"
    text = (DATA / "contract-client.cinch.in").read_text()
    text = (text.replace("{{next}}", more).replace("{{workers}}", "\n".join(workers))
            .replace("{{consume}}", consume))
    return text.replace("walk", "refresh").replace("rest", "tail") if case == "renamed" else text


def expected_blocks(case, count, *, stop=0, chunk=DEFAULT_CHUNK, select=1):
    """Optimal header count, including production but excluding process startup."""
    done = min(count, stop) if stop else count
    if case == "observed":
        return min(count, ((done + chunk - 1) // chunk) * chunk)
    return 2 * done if case == "retained" else done


def validate(case, count, outputs, *, stop=0, chunk=DEFAULT_CHUNK, select=1):
    if case not in CASES or min(count, stop) < 0 or chunk <= 0 or select not in (0, 1):
        return False
    done = min(count, stop) if stop else count
    chunks = (done + chunk - 1) // chunk
    visits = done if case == "observed" else 0
    # The fold of 1..n is a sum of geometric sums. Keep two extra
    # factors of 32 for the exact divisions before reducing to a word.
    modulus = 1 << 64
    series = (pow(33, done, modulus * 32**2) - 1) // 32
    original = (33 * series - done) // 32
    updated = (original + series) % modulus
    if case == "choice" and not select:
        updated = 0
    held = original % modulus if case == "retained" else 0
    return outputs == [updated, held, done, chunks, visits]
