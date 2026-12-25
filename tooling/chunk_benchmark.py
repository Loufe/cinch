"""Common checks for separately built clients with a dynamic chunk size."""
import hashlib
import re

from callback_benchmark import digest


def boundaries():
    for chunk in (1, 4, 17, 4096):
        for n in sorted({0, 1, chunk - 1, chunk, chunk + 1, chunk * 3 + 2}):
            yield n, chunk, 0
        for stop in sorted({1, chunk - 1, chunk, chunk + 1, chunk * 2, chunk * 3 + 2, chunk * 3 + 3} - {0}):
            yield chunk * 3 + 2, chunk, stop


def header_blocks(counters):
    match = re.search(r"\bheader-blocks=(\d+)\b", counters)
    if not match:
        raise RuntimeError(f"missing header allocation count in {counters}")
    return int(match[1])


def verify_sources(corpus, rows, imports=()):
    providers = {"fixture/provider": corpus.provider_source(), **dict(imports)}
    hashes = {k: hashlib.sha256(v.encode()).hexdigest() for k, v in providers.items()}
    for label, row in rows.items():
        _, case = label.split("-", 1)
        source = hashlib.sha256(corpus.source(case).encode()).hexdigest()
        if row["source_sha256"] != source:
            raise RuntimeError(f"{label}: saved client differs from this workload")
        if not row["builds"] or any(b["import_sources"] != hashes for b in row["builds"]):
            raise RuntimeError(f"{label}: saved imports differ from this workload")
        if any(b["emitted_sha256"] != row["raw"]["sha256"] for b in row["builds"]):
            raise RuntimeError(f"{label}: repeated emission changed IR")


def verify_report(corpus, data, imports=()):
    if data["driver_sha256"] != digest(corpus.DRIVER):
        raise RuntimeError("saved driver differs from this timing protocol")
    verify_sources(corpus, data["results"], imports)
