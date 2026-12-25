"""Re-time compiled CT-200 pairs in ns per countdown input."""
import hashlib

from callback_benchmark import DATA, digest
from paired_resample import cli, resample_pairs
import worker_workload as corpus


def configure(data):
    if data["driver_sha256"] != digest(corpus.DRIVER):
        raise RuntimeError("saved driver differs from this timing protocol")
    for label, row in data["results"].items():
        case = label.split("-", 1)[1]
        if row["source_sha256"] != hashlib.sha256(corpus.source(case).encode()).hexdigest():
            raise RuntimeError(f"{label}: saved client changed")
        if case == "imported" and row["provider_sha256"] != digest(DATA / "worker-provider.cinch"):
            raise RuntimeError(f"{label}: saved provider changed")
    return "countdown input", corpus.COUNT, corpus.validate, {}


def resample(root, counts, samples, seed, cases):
    return resample_pairs(root, counts, samples, seed, cases, configure)


if __name__ == "__main__":
    cli(__doc__, resample, 200)
