"""Check a complete release directory, optionally against saved GitHub API metadata.

python3 tools/check-release-sums.py DIRECTORY [--github-json RELEASE.json]
Save metadata outside DIRECTORY with gh api repos/OWNER/REPO/releases/tags/TAG.
After a partial rebuild, assemble the final set first, including unchanged files.
The checker never replaces files or publishes anything.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(block)
    return sha.hexdigest()


def compare(label, expected, actual):
    for name in sorted(expected.keys() | actual.keys()):
        if name not in expected:
            yield f"{label}: unexpected file {name}"
        elif name not in actual:
            yield f"{label}: missing file {name}"
        elif expected[name] != actual[name]:
            yield f"{label}: SHA256 mismatch for {name}"


def check(directory, github=None):
    manifest = directory / "SHA256SUMS"
    actual = {}
    for path in directory.iterdir():
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"Expected regular file: {path}")
        if path != manifest:
            actual[path.name] = digest(path)

    expected = {}
    for line in manifest.read_text(encoding="utf8").splitlines():
        match = re.fullmatch(r"([0-9a-f]{64}) [ *]([^/\\]+)", line)
        if not match or match[2] in expected:
            raise ValueError(f"Invalid or duplicate SHA256SUMS entry: {line!r}")
        expected[match[2]] = match[1]
    if not expected:
        raise ValueError("Empty SHA256SUMS")
    errors = list(compare("SHA256SUMS", expected, actual))
    if github:
        remote = {}
        for asset in json.loads(github.read_text(encoding="utf8"))["assets"]:
            name = asset["name"]
            value = asset.get("digest") or ""
            if name in remote or not re.fullmatch(r"sha256:[0-9a-f]{64}", value):
                raise ValueError(f"Duplicate asset or missing digest: {name}")
            remote[name] = value[7:]
        actual[manifest.name] = digest(manifest)
        errors.extend(compare("GitHub", remote, actual))
    return errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--github-json", type=Path)
    args = parser.parse_args()
    try:
        errors = check(args.directory, args.github_json)
    except (OSError, ValueError, KeyError, TypeError) as exc:
        sys.exit(str(exc))
    if errors:
        sys.exit("\n".join(errors))
