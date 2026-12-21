"""Explicit local version bump. Run from the repository root."""
from pathlib import Path
import re
import sys
import tomllib

version, = sys.argv[1:]
if not re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", version):
    raise SystemExit("Expected X.Y.Z")
manifest = Path("Cargo.toml")
ws = tomllib.loads(manifest.read_text())["workspace"]
old = ws["package"]["version"]
if tuple(map(int, version.split("."))) <= tuple(map(int, old.split("."))):
    raise SystemExit(f"Expected version newer than {old}")
changes = {manifest: manifest.read_text().replace(f'version = "{old}"', f'version = "{version}"', 1)}
lock = Path("Cargo.lock")
data = lock.read_text()
for member in ws["members"]:
    pkg = tomllib.loads((Path(member) / "Cargo.toml").read_text())["package"]
    if pkg.get("version") != {"workspace": True}:
        continue
    match = f'name = "{pkg["name"]}"\nversion = "{old}"'
    if data.count(match) != 1:
        raise SystemExit(match)
    data = data.replace(match, match.replace(old, version))
changes[lock] = data
android = Path("android/app/build.gradle.kts")
data = android.read_text()
if f'versionName = "{old}"' not in data or not re.search(r"versionCode = \d+", data):
    raise SystemExit("Check Android version")
changes[android] = re.sub(r"versionCode = (\d+)", lambda m: f"versionCode = {int(m[1])+1}",
                          data.replace(f'versionName = "{old}"', f'versionName = "{version}"'), count=1)
for file in [Path("README.md"), *Path("docs/readme").glob("README.*.md")]:
    changes[file] = re.sub(rf"(?<!\d){re.escape(old)}(?!\d)", version, file.read_text())
for file, label in [("ROADMAP.md", "текущая версия"), ("docs/roadmap/ROADMAP.en.md", "current version")]:
    p = Path(file)
    changes[p] = p.read_text().replace(f"({label} {old})", f"({label} {version})")
notes = Path("../release-notes")
template = notes / "notes-template.md"
draft = notes / f"notes-{version}.md"
if template.exists() and not draft.exists():
    changes[draft] = template.read_text().split("-->", 1)[-1].lstrip().replace("X.Y.Z", version)
for path, text in changes.items():
    path.write_text(text)
print(old, "→", version)
