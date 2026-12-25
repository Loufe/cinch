"""Resample paired consuming traversals in ns per element, excluding list production."""
import argparse
from functools import partial
from pathlib import Path

import contract_workload as corpus
from bench_contracts import environment
from chunk_benchmark import verify_report
from paired_resample import resample_pairs


def configure(data, *, chunk):
    verify_report(corpus, data)
    return "element", corpus.COUNT, partial(corpus.validate, chunk=chunk), environment(chunk, 0, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--chunk", type=int, default=corpus.DEFAULT_CHUNK)
    parser.add_argument("--counts", type=int, nargs="+", default=[4097, 100003, 1000001])
    parser.add_argument("--samples", type=int, default=31)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--case", action="append", default=[], choices=corpus.CASES)
    args = parser.parse_args()
    if not 0 < args.chunk < 2**63:
        parser.error("chunk must fit a positive I64")
    resample_pairs(args.work.resolve(), args.counts, args.samples, args.seed, args.case,
                   partial(configure, chunk=args.chunk))


if __name__ == "__main__":
    main()
