#!/usr/bin/env python3
"""Remove `#[diverges]` markers the checker proves it does not need.

The seed warns when a `#[diverges]` definition is proved terminating
(`redundant-diverges`). This reads those warnings for the base library and
deletes the markers, then checks again: a caller is only redundant once the
definitions it calls are, so the removal runs to a fixed point.

The judge is the compiler binary given with `--cinch`. Every compiler that
checks the base library from source has to accept the result, and the
bootstrap's stage 0 is the pinned seed, not the tree's. So in a feature lane
the judge is the pinned seed (`build/bootstrap/stage0/cinch`, the default),
and the markers only a newer checker can retire wait for the stage 0 pin to
move; run this again with the new seed at that epoch.

    tooling/strip_redundant_diverges.py                 # pinned seed judges
    tooling/strip_redundant_diverges.py --cinch seed/target/release/cinch
    tooling/strip_redundant_diverges.py --dry-run       # list, change nothing
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MARKER = "#[diverges]"
REDUNDANT = re.compile(r"warning: `#\[diverges\]` on `([^`]+)` in `([^`]+)` is redundant")
FAILED_IN = re.compile(r"\(in cinch/stdlib/(.+)\.cinch\)")
NAMED = re.compile(r"`([^`]+)`")


def modules_with_markers(base: Path) -> list[str]:
    found = []
    for path in sorted(base.rglob("*.cinch")):
        if any(line.strip() == MARKER for line in path.read_text().splitlines()):
            found.append(path.relative_to(base).with_suffix("").as_posix())
    return found


def marker_above(lines: list[str], name: str) -> list[int]:
    """Line numbers of the marker on each signature of `name`."""
    signature = re.compile(r"^\s*" + re.escape(name) + r"\s*:")
    hits = []
    for index, line in enumerate(lines):
        if not signature.match(line):
            continue
        above = index - 1
        while above >= 0 and lines[above].strip() != MARKER and lines[above].lstrip().startswith("#["):
            above -= 1
        if above >= 0 and lines[above].strip() == MARKER:
            hits.append(above)
    return hits


def remove(base: Path, module: str, name: str) -> bool:
    path = base / f"{module}.cinch"
    if not path.exists():
        return False
    lines = path.read_text().split("\n")
    hits = marker_above(lines, name.split("/")[-1])
    if len(hits) != 1:
        return False
    del lines[hits[0]]
    path.write_text("\n".join(lines))
    return True


def restore(base: Path, module: str, name: str) -> bool:
    path = base / f"{module}.cinch"
    if not path.exists():
        return False
    lines = path.read_text().split("\n")
    signature = re.compile(r"^\s*" + re.escape(name) + r"\s*:")
    hits = [index for index, line in enumerate(lines) if signature.match(line)]
    if len(hits) != 1 or marker_above(lines, name):
        return False
    indent = re.match(r"^\s*", lines[hits[0]]).group(0)
    lines.insert(hits[0], indent + MARKER)
    path.write_text("\n".join(lines))
    return True


def check(cinch: Path, modules: list[str]) -> tuple[int, str]:
    with tempfile.TemporaryDirectory() as scratch:
        program = Path(scratch) / "all-base-modules.cinch"
        imports = "".join(f"import {module} as M{index}\n" for index, module in enumerate(modules))
        program.write_text(imports + "\nmain: Int\nmain = 0\n")
        env = dict(os.environ, CINCH_BASE_ARTIFACT="0", CINCH_BASE_CACHE="0")
        done = subprocess.run([str(cinch), "check", str(program)], env=env, capture_output=True, text=True)
        return done.returncode, done.stderr + done.stdout


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cinch", type=Path, default=ROOT / "build/bootstrap/stage0/cinch")
    parser.add_argument("--base", type=Path, default=ROOT / "seed/prelude")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--max-rounds", type=int, default=64)
    args = parser.parse_args()
    if not args.cinch.exists():
        print(f"no compiler at {args.cinch}; build it or pass --cinch", file=sys.stderr)
        return 2

    modules = modules_with_markers(args.base)
    restored: set[str] = set()
    removed = 0
    for round_number in range(args.max_rounds):
        status, log = check(args.cinch, modules)
        if status != 0:
            errors = [line for line in log.splitlines() if line.startswith("cinch:")]
            first = errors[0] if errors else log.strip().splitlines()[-1] if log.strip() else "no output"
            where = FAILED_IN.search(first)
            named = NAMED.search(first)
            # A marker this run removed and the checker wants back: half of a
            # cycle whose other half stays marked.
            if removed and where and named and restore(args.base, where.group(1), named.group(1)):
                restored.add(f"{where.group(1)}.{named.group(1)}")
                removed -= 1
                print(f"round {round_number}: restored {where.group(1)}.{named.group(1)}")
                continue
            # A module that does not check here (another platform, a missing
            # package) is left out and the rest go on.
            if not removed and where and where.group(1) in modules:
                modules.remove(where.group(1))
                print(f"round {round_number}: skipping {where.group(1)}: {first[:160]}")
                continue
            print(f"round {round_number}: the base library does not check: {first}", file=sys.stderr)
            return 1
        redundant = defaultdict(set)
        for match in REDUNDANT.finditer(log):
            if f"{match.group(2)}.{match.group(1)}" not in restored:
                redundant[match.group(2)].add(match.group(1))
        count = sum(len(names) for names in redundant.values())
        print(f"round {round_number}: {count} redundant")
        if count == 0:
            break
        if args.dry_run:
            for module in sorted(redundant):
                for name in sorted(redundant[module]):
                    print(f"  {module}.{name}")
            return 0
        progress = 0
        for module in sorted(redundant):
            for name in sorted(redundant[module]):
                if remove(args.base, module, name):
                    progress += 1
                else:
                    restored.add(f"{module}.{name}")
                    print(f"  left {module}.{name}: no single marked signature")
        removed += progress
        if progress == 0:
            break
    print(f"removed {removed} markers; kept {len(restored)} the checker asked back or could not place")
    return 0


if __name__ == "__main__":
    sys.exit(main())
