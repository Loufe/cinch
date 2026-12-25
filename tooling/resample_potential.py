"""Resample paired frame expansion in ns per boxed input node."""
import potential_workload as corpus
from chunk_benchmark import verify_report
from paired_resample import cli, resample_pairs


def configure(data):
    verify_report(corpus, data)
    return "node", corpus.COUNT, corpus.validate, {}


def resample(root, counts, samples, seed, cases):
    return resample_pairs(root, counts, samples, seed, cases, configure)


if __name__ == "__main__":
    cli(__doc__, resample, 196)
