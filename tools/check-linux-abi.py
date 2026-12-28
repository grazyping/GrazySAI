#!/usr/bin/env python3
"""Reject GNU/Linux x86-64 builds requiring libraries newer than Debian 13."""
import os
from pathlib import Path
import re
import subprocess
import sys

LIMITS = {"GLIBC": (2, 41), "GLIBCXX": (3, 4, 33), "CXXABI": (1, 3, 15)}


def check(path):
    info = subprocess.run(
        ["readelf", "--wide", "--file-header", "--version-info", str(path)],
        env={**os.environ, "LC_ALL": "C"}, check=True, text=True, stdout=subprocess.PIPE,
    ).stdout
    if not re.search(r"Machine:\s+Advanced Micro Devices X86-64", info):
        raise SystemExit(f"{path}: expected an x86-64 ELF file")
    versions = {}
    for lib, number in re.findall(r"Name:\s+(GLIBC|GLIBCXX|CXXABI)_([0-9.]+)\b", info):
        version = tuple(map(int, number.split(".")))
        if version > LIMITS[lib]:
            raise SystemExit(f"{path}: {lib}_{number} exceeds the Debian 13 baseline")
        versions[lib] = max(versions.get(lib, ()), version)
    if "GLIBC" not in versions:
        raise SystemExit(f"{path}: missing GNU libc version requirements")
    print(path.name, *(k + "_" + ".".join(map(str, v)) for k, v in sorted(versions.items())))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("usage: check-linux-abi.py PROGRAM [PROGRAM ...]")
    for filename in sys.argv[1:]:
        check(Path(filename))
