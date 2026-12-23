"""Forced SSH command for the unprivileged cinch-site account."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile

BASE = Path("/srv/cinch")
LIMIT = 384 * 1024 * 1024
REQUIRED = ("index.html", "404.html", "install.sh", "documentation/index.html",
            "packages/index.json", "downloads/index.html", "pagefind/pagefind.js",
            "playground/index.html", "playground/orbital-clock.wasm", "sitemap-0.xml")


def unpack(stream, stage, digest):
    # Bound upload and expansion separately. Never extract links or archive metadata.
    with tempfile.TemporaryFile(dir=stage) as archive:
        sha = hashlib.sha256()
        while block := stream.read(1024 * 1024):
            if archive.tell() + len(block) > LIMIT:
                raise ValueError("archive too large")
            sha.update(block)
            archive.write(block)
        if sha.hexdigest() != digest:
            raise ValueError("archive checksum mismatch")
        archive.seek(0)
        size = 0
        with tarfile.open(fileobj=archive, mode="r|gz") as tar:
            for i, member in enumerate(tar):
                name = Path(member.name)
                size += member.size
                if i >= 20000 or size > LIMIT or member.size < 0:
                    raise ValueError("expanded site too large")
                if name.is_absolute() or ".." in name.parts:
                    raise ValueError("invalid path")
                dest = stage / name
                if member.isdir():
                    dest.mkdir(parents=True, exist_ok=True)
                elif member.isfile() and not member.issparse():
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    with tar.extractfile(member) as src, dest.open("xb") as dst:
                        shutil.copyfileobj(src, dst)
                else:
                    raise ValueError("only regular files and directories allowed")
    for item in REQUIRED:
        path = stage / item
        if not path.is_file() or not path.stat().st_size:
            raise ValueError(f"missing {item}")
    catalogue = json.loads((stage / "packages/index.json").read_bytes())
    if catalogue["fallback"] or catalogue["sample"]:
        raise ValueError("invalid catalogue")


def smoke(root):
    for url, file in [("", "index.html"), ("install.sh", "install.sh"),
                      ("documentation/", "documentation/index.html")]:
        body = subprocess.check_output([
            "curl", "-qfsS", "--max-time", "12", "--noproxy", "*",
            "--cacert", "/etc/cinch-site-ca.pem",
            "--resolve", "cinch.systems:443:127.0.0.1", "https://cinch.systems/" + url,
        ])
        if body != (root / file).read_bytes():
            raise ValueError("origin mismatch for " + file)


def activate(base, target):
    current = base / "current"
    previous = os.readlink(current) if current.is_symlink() else None

    def switch(link):
        tmp = base / ".next"
        tmp.unlink(missing_ok=True)
        tmp.symlink_to(link)
        tmp.replace(current)

    switch(target)
    try:
        smoke(current)
    except BaseException:
        if previous is None:
            current.unlink()
        else:
            switch(previous)
        raise


def receive(command, stream, base):
    match = re.fullmatch(r"(publish|verify) ([0-9a-f]{40}) ([0-9a-f]{64})", command)
    if not match:
        raise ValueError("expected website release")
    mode, commit, digest = match.groups()
    releases = base / "releases"
    with (base / ".deploy.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if shutil.disk_usage(base).free < 2 * LIMIT + 2**30:
            raise ValueError("insufficient free disk space")
        with tempfile.TemporaryDirectory(dir=releases) as tmp:
            stage = Path(tmp) / "site"
            stage.mkdir()
            unpack(stream, stage, digest)
            if mode == "verify":
                smoke(stage)
                print("Verified against active origin without switching")
                return
            release = releases / (commit[:12] + "-" + digest[:16])
            if not release.exists():
                stage.rename(release)
            activate(base, release.relative_to(base))
            print("Active release", release.name)


if __name__ == "__main__":
    os.umask(0o022)
    signal.signal(signal.SIGHUP, signal.SIG_IGN)
    try:
        receive(os.environ.get("SSH_ORIGINAL_COMMAND", ""), sys.stdin.buffer, BASE)
    except (OSError, ValueError, tarfile.TarError, subprocess.CalledProcessError) as error:
        sys.exit(f"Site upload failed: {error}")
