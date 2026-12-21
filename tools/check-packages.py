"""Verify packed help byte for byte, including ZIP CRC and TAR contents."""
import configparser
import io
from pathlib import Path, PurePosixPath
import json
import re
import struct
import subprocess
import tempfile
import sys
import tarfile
import zipfile

docs, directory = map(Path, sys.argv[1:])
expected = {p.relative_to(docs).as_posix(): p.read_bytes() for p in docs.rglob("*") if p.is_file()}
if sum(k.endswith("/manual.md") for k in expected) != 10:
    raise SystemExit("Expected ten manuals")


def check_krita(path, root, names, read):
    source = Path(__file__).resolve().parents[1] / "plugins/krita"
    plugin, manual = f"{root}/GrazySAI-Krita.zip", f"{root}/GrazySAI-Krita.md"
    for name in (plugin, manual):
        if names.count(name) != 1:
            raise ValueError(f"{path}: missing or duplicate {name}")
    if read(manual) != (source / "README.md").read_bytes():
        raise ValueError(f"{path}: Krita instructions mismatch")
    files = ["grazysai_convert.desktop", "grazysai_convert/__init__.py"]
    with zipfile.ZipFile(io.BytesIO(read(plugin))) as archive:
        if sorted(archive.namelist()) != sorted([*files, "grazysai_convert/"]):
            raise ValueError(f"{path}: unexpected Krita plugin contents")
        for name in files:
            if archive.read(name) != (source / name).read_bytes():
                raise ValueError(f"{path}: Krita plugin mismatch in {name}")


def check(path, names, read):
    names = list(names)
    match = re.fullmatch(r"(GrazySAI-[0-9.]+-(linux|windows|windows7|freebsd)-x86_64)\.(?:tar\.gz|zip)", path.name)
    if match:
        root, system = match.groups()
        suffix = ".exe" if system.startswith("windows") else ""
        programs = ["GrazySAI"]
        if system in ("linux", "windows"):
            programs.extend(["GrazySAI-Studio", "GrazySAI-Convert"])
        required = {f"{root}/{prog}{suffix}" for prog in programs}
        if system == "windows7":
            required.add(f"{root}/gspathcch.dll")
        if required.difference(names):
            raise ValueError(f"{path}: missing {required.difference(names)}")
        if system in ("linux", "windows"):
            check_krita(path, root, names, read)
    if path.suffix == ".apk" and "lib/arm64-v8a/libgrazysai.so" not in names:
        raise ValueError(f"{path}: missing ARM64 library")
    if path.name.endswith("macos-universal.zip") and "GrazySAI.app/Contents/MacOS/GrazySAI" not in names:
        raise ValueError(f"{path}: missing macOS executable")
    found = {}
    for name in names:
        parts = PurePosixPath(name).parts
        if ".." in parts or PurePosixPath(name).is_absolute():
            raise ValueError(name)
        if any(x.lower().startswith(("roadmap", "44-plan")) for x in parts):
            raise ValueError(name)
        if "Documentation" in parts:
            key = "/".join(parts[parts.index("Documentation")+1:])
            if key in found:
                raise ValueError(name)
            found[key] = read(name)
    if found != expected:
        raise ValueError(f"{path}: documentation mismatch")
    print(path.name, len(found))


packages = [p for p in directory.iterdir() if p.name.endswith((".zip", ".apk", ".tar.gz", ".pkg", ".flatpak", ".AppImage"))]
if not packages:
    raise SystemExit(f"{directory}: no ZIP, TAR.GZ, PKG, AppImage, Flatpak or APK packages to check")
for file in packages:
    if file.name.endswith("-Documentation.zip"):
        raise SystemExit(f"{file}: standalone documentation archive in release")
    if file.suffix in {".zip", ".apk"}:
        with zipfile.ZipFile(file) as archive:
            if archive.testzip():
                raise ValueError(file)
            check(file, [i.filename for i in archive.infolist() if not i.is_dir()], archive.read)
    elif file.name.endswith(".tar.gz"):
        with tarfile.open(file) as tar:
            check(file, [i.name for i in tar if i.isfile()], lambda n: tar.extractfile(n).read())
    elif file.suffix == ".AppImage":
        # Type 2 x86_64 AppImage. SquashFS follows the ELF section table.
        # Never execute a release artifact during verification.
        with file.open("rb") as stream:
            header = stream.read(64)
            if (len(header) != 64 or header[:6] != b"\x7fELF\x02\x01" or header[8:11] != b"AI\x02"
                    or struct.unpack_from("<H", header, 18)[0] != 62):
                raise ValueError(f"{file}: invalid x86_64 AppImage header")
            table, = struct.unpack_from("<Q", header, 40)
            size, count = struct.unpack_from("<HH", header, 58)
            offset = table + size * count
            if not count or size != 64 or offset >= file.stat().st_size:
                raise ValueError(f"{file}: invalid AppImage offset")
        with tempfile.TemporaryDirectory() as tmp:
            tree = Path(tmp) / "AppDir"
            subprocess.run(["unsquashfs", "-no-progress", "-strict-errors", "-o", str(offset),
                            "-d", tree, file.resolve()], check=True)
            binary = tree / "usr/bin/GrazySAI"
            launcher = tree / "AppRun"
            if (not launcher.is_symlink() or launcher.readlink() != Path("usr/bin/GrazySAI")
                    or binary.resolve() != binary.absolute() or not binary.is_file()
                    or not binary.stat().st_size or not binary.stat().st_mode & 0o111):
                raise ValueError(f"{file}: invalid AppRun or executable")
            docs_root = tree / "usr/share/doc/grazysai/Documentation"
            if docs_root.resolve() != docs_root.absolute():
                raise ValueError(f"{file}: unexpected documentation link")
            members = [p.relative_to(tree).as_posix() for p in docs_root.rglob("*")
                       if not p.is_symlink() and p.is_file()]
            check(file, members, lambda name: (tree / name).read_bytes())
    elif file.suffix == ".flatpak":
        # Inspect the finished bundle without installing it in the user's profile.
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            tree = Path(tmp) / "tree"
            app_id = "io.github.grazyping.GrazySAI"
            ostree = ["ostree", f"--repo={repo}"]
            subprocess.run([*ostree, "init", "--mode=archive-z2"], check=True)
            subprocess.run(["flatpak", "build-import-bundle", repo, file], check=True)
            subprocess.run([*ostree, "checkout", "-U", f"app/{app_id}/x86_64/master", tree], check=True)
            if any(p.is_symlink() for p in tree.rglob("*")):
                raise ValueError(f"{file}: unexpected symbolic link")
            metadata = configparser.ConfigParser(interpolation=None)
            metadata.read(tree / "metadata")
            app = metadata["Application"]
            binary = tree / "files/bin/GrazySAI"
            if (app["name"] != app_id or app["command"] != "GrazySAI" or not binary.is_file()
                    or not binary.stat().st_size or not binary.stat().st_mode & 0o111):
                raise ValueError(f"{file}: invalid application or executable")
            members = [p.relative_to(tree).as_posix() for p in tree.rglob("*") if p.is_file()]
            check(file, members, lambda name: (tree / name).read_bytes())
    elif file.suffix == ".pkg":
        # FreeBSD pkg archives are zstd-compressed and store absolute /usr/local paths.
        # Read them without extracting files onto the host, including on Python < 3.14.
        with tempfile.TemporaryFile() as stream:
            subprocess.run(["zstd", "-dc", file], stdout=stream, check=True)
            stream.seek(0)
            with tarfile.open(fileobj=stream) as tar:
                meta = json.load(tar.extractfile("+COMPACT_MANIFEST"))
                if file.name != f"grazysai-{meta['version']}.pkg":
                    raise ValueError(f"{file}: wrong package version")
                missing = {"fontconfig", "dejavu", "mesa-libs", "mesa-dri", "libX11",
                           "libXcursor", "libXi", "libXrandr", "libxkbcommon"} - meta["deps"].keys()
                if missing:
                    raise ValueError(f"{file}: missing dependencies {missing}")
                members = [m.name for m in tar if m.isfile() and m.name.startswith("/usr/local/")]
                if "/usr/local/bin/GrazySAI" not in members:
                    raise ValueError(f"{file}: missing executable")
                check(file, [name[1:] for name in members], lambda n: tar.extractfile("/" + n).read())
