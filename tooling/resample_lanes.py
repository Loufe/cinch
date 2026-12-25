"""Re-time compiled CT-213 pairs in isolation, reporting ns per U32 word.

Reproduce the full, disjoint, zero-offset timing run. Each warmup and timed
execution checks the processed length, checksum and observable visit count.
The executable's driver also checks every result word before returning.
"""
import hashlib

import lane_workload as corpus
from bench_lanes import COUNT, DRIVER, validate
from callback_benchmark import digest
from paired_resample import cli, resample_pairs


def configure(data):
    if data["driver_sha256"] != digest(DRIVER):
        raise RuntimeError("saved lane driver differs from this timing protocol")
    provider = hashlib.sha256(corpus.provider_source().encode()).hexdigest()
    for label, row in data["results"].items():
        _, case = label.split("-", 1)
        source = hashlib.sha256(corpus.source(case).encode()).hexdigest()
        if row["source_sha256"] != source:
            raise RuntimeError(f"{label}: saved client differs from this workload")
        if not row["builds"] or any(b["provider_source_sha256"] != provider for b in row["builds"]):
            raise RuntimeError(f"{label}: saved provider differs from this workload")
    return "U32 word", COUNT, validate, dict(LANE_ALIAS="0", LANE_STOP="0", LANE_OFFSET="0")


def resample(root, counts, samples, seed, cases=()):
    # Match lane_count's bound before launching even the first warmup.
    if any(n > (2**63 - 1) // 8 for n in counts):
        raise ValueError("lane counts must fit the driver's INT64_MAX / 8 limit")
    return resample_pairs(root, counts, samples, seed, cases, configure)


if __name__ == "__main__":
    cli(__doc__, resample, 215)
