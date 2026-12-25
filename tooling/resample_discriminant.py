"""Re-time compiled CT-211 pairs without compiler or linker contention."""
from discriminant_workload import validate
from paired_resample import cli, resample_pairs


def configure(data):
    return "input row", "BOOLEAN_COUNT", validate, {"DISCRIMINANT_STOP": "0"}


def resample(root, counts, samples, seed, cases=()):
    return resample_pairs(root, counts, samples, seed, cases, configure)


if __name__ == "__main__":
    cli(__doc__, resample, 213)
