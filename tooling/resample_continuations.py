"""Re-time compiled continuation pairs, including first pool startup, in ns per tick."""
import argparse
from functools import partial
from pathlib import Path

import continuation_workload as corpus
from bench_continuations import environment
from chunk_benchmark import verify_report
from paired_resample import resample_pairs


def configure(data, *, chunk, threads):
    verify_report(corpus, data, (("effect/parallel", corpus.rounds_source()),))
    return "tick", corpus.COUNT, partial(corpus.validate, chunk=chunk), environment(threads, chunk, 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--threads", type=int, default=2)
    parser.add_argument("--chunk", type=int, default=corpus.DEFAULT_CHUNK)
    parser.add_argument("--counts", type=int, nargs="+", default=[4097, 100003, 1000001])
    parser.add_argument("--samples", type=int, default=31)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--case", action="append", default=[], choices=corpus.CASES)
    args = parser.parse_args()
    if not 0 < args.chunk < 2**63 or args.threads <= 0:
        parser.error("chunk must fit a positive I64 and threads must be positive")
    resample_pairs(args.work.resolve(), args.counts, args.samples, args.seed, args.case,
                   partial(configure, chunk=args.chunk, threads=args.threads))


if __name__ == "__main__":
    main()
