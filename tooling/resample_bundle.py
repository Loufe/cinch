"""Re-time compiled CT-212 pairs using the saved drain or Halt protocol.

Each sample and both warmups check the checksum, exact reads and visits.
Times are ns per source item for drains and per accepted visit for Halt.
"""
from functools import partial

from bench_bundle import COUNT, timed_validate, timing_env
from callback_benchmark import DATA, digest
from paired_resample import cli, resample_pairs


def configure(data):
    if data["driver_sha256"] != digest(DATA / "bundle-driver.c"):
        raise RuntimeError("saved bundle driver differs from this timing protocol")
    units = {row["timed_unit"] for row in data["results"].values()}
    if units not in ({"accepted visit"}, {"source item"}):
        raise ValueError(f"expected exactly one bundle protocol, got {units}")
    unit = units.pop()
    halt = unit == "accepted visit"
    return unit, COUNT, partial(timed_validate, halt=halt), timing_env(halt)


def resample(root, counts, samples, seed, cases=()):
    return resample_pairs(root, counts, samples, seed, cases, configure)


if __name__ == "__main__":
    cli(__doc__, resample, 214)
