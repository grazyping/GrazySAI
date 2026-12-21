"""Bundle the local Linux release build using the project's Flatpak metadata."""
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
docs, output = map(Path, sys.argv[1:])
manifest = json.loads((root / "io.github.grazyping.GrazySAI.json").read_text())
app_id = manifest["id"]
command = manifest["command"]
if platform.machine() != "x86_64":
    raise SystemExit("Expected an x86_64 Linux build")
runtime = f'x86_64/{manifest["runtime-version"]}'
with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
    stage = Path(tmp)
    app = stage / "app"
    files = app / "files"
    for source, dest in [
        (root / "target/release" / command, files / "bin" / command),
        (root / "assets/grazysai.png", files / f"share/icons/hicolor/256x256/apps/{app_id}.png"),
        (root / f"assets/{app_id}.desktop", files / f"share/applications/{app_id}.desktop"),
        (root / f"assets/{app_id}.metainfo.xml", files / f"share/metainfo/{app_id}.metainfo.xml"),
    ]:
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(source, dest)
    shutil.copytree(docs, files / "share/doc/grazysai/Documentation")
    (app / "metadata").write_text(
        f'[Application]\nname={app_id}\nruntime={manifest["runtime"]}/{runtime}\nsdk={manifest["sdk"]}/{runtime}\n'
    )
    repo = stage / "repo"
    bundle = stage / output.name
    subprocess.run(["flatpak", "build-finish", f"--command={command}", *manifest["finish-args"], app], check=True)
    subprocess.run(["flatpak", "build-export", repo, app, "master"], check=True)
    subprocess.run(["flatpak", "build-bundle", repo, bundle, app_id, "master"], check=True)
    bundle.replace(output)
