#!/usr/bin/env python3
"""Offline integrity checks for the Linux-produced ad-hoc Universal 2 test ZIP."""
import argparse
import json
from hashlib import sha256, sha1
from pathlib import Path
import plistlib
import re
import runpy
import stat
import struct
import subprocess
import sys
import tempfile
import unicodedata
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PREFIX = "GrazySAI.app/Contents/"
IDENT = "io.github.grazyping.GrazySAI"
CPUS = {0x1000007: ("x86_64", 3), 0x100000c: ("arm64", 0)}
MIN_OS = 11 << 16


def require(ok, message):
    if not ok:
        raise ValueError(message)


def region(data, offset, size):
    require(0 <= offset <= len(data) and 0 <= size <= len(data)-offset, "truncated binary")
    return data[offset:offset+size]


def string(data, offset):
    value, end, _ = bytes(data[offset:]).partition(b"\0")
    require(end and value, "missing string terminator")
    return value.decode("utf-8")


def signature(data, offset, length, info, resources):
    sig = region(data, offset, length)
    magic, size, count = struct.unpack_from(">3I", sig)
    require(magic == 0xfade0cc0 and size <= length and count == 3, "unexpected signature layout")
    require(not any(sig[size:]), "unexpected data after signature")
    blobs = {}
    for i in range(count):
        slot, start = struct.unpack_from(">2I", sig, 12 + 8*i)
        magic, n = struct.unpack_from(">2I", sig, start)
        require(slot not in blobs and start >= 12 + 8*count and n >= 8 and start+n <= size, "invalid signature slot")
        require({0: 0xfade0c02, 2: 0xfade0c01, 65536: 0xfade0b01}.get(slot) == magic, "signature blob type")
        blobs[slot] = sig[start:start+n]
    require(len(blobs[65536]) == 8, "expected an ad-hoc build without CMS")
    cd = blobs[0]
    flags, hashes, identifier, special, pages, limit, width, kind, _, power = struct.unpack_from(">6I4B", cd, 12)
    require(flags & 2 and string(cd, identifier) == IDENT, "wrong signing identifier or missing ad-hoc flag")
    require((width, kind, special, limit) == (32, 2, 3, offset) and 12 <= power <= 16, "invalid code coverage")
    page = 1 << power
    require(pages == (limit+page-1)//page and hashes+pages*width == len(cd), "wrong page count")
    for slot, payload in enumerate((info, blobs[2], resources), 1):
        require(sha256(payload).digest() == region(cd, hashes-slot*width, width), f"signature special slot {slot}")
    for i in range(pages):
        actual = sha256(data[i*page:min(limit, (i+1)*page)]).digest()
        require(actual == region(cd, hashes+i*width, width), f"signature mismatch on page {i}")
    return pages


def check_slice(data, cpu, subtype, info, resources, sdk):
    magic, arch, sub, kind, count, size, flags, _ = struct.unpack_from("<8I", data)
    require((magic, arch, sub, kind) == (0xfeedfacf, cpu, subtype, 2), "Mach-O executable header")
    require(flags & 0x200000 and flags & 4, "PIE or dynamic linking missing")
    pos = 32
    commands = {}
    segments = {}
    libraries = set()
    for _ in range(count):
        cmd, length = struct.unpack_from("<II", data, pos)
        require(length >= 8 and length % 8 == 0 and pos+length <= 32+size, "invalid load command")
        raw = region(data, pos, length)
        pos += length
        if cmd == 0x19:
            name = string(raw, 8)
            off, n, _, prot = struct.unpack_from("<QQii", raw, 40)
            region(data, off, n)
            require(name not in segments and (prot & 6) != 6, f"invalid segment {name}")
            segments[name] = off, n, prot
        if cmd in (12, 0x80000018, 0x8000001f, 0x80000023, 0x20):
            path = string(raw, struct.unpack_from("<I", raw, 8)[0])
            require(path.startswith(("/usr/lib/", "/System/Library/Frameworks/"))
                    and ".." not in Path(path).parts, f"non-system library {path}")
            stub = sdk / (path[1:].removesuffix(".dylib") + ".tbd")
            require(stub.is_file(), f"no SDK stub for {path}")
            with stub.open() as stream:
                header = stream.read(4096)
            targets = re.search(r"(?m)^targets:\s*\[([^]]+)\]", header)
            name = re.search(r"(?m)^install-name:\s*(.+)$", header)
            require(name and name[1].strip().strip("'\"") == path, f"SDK install name mismatch for {path}")
            arch = CPUS[cpu][0] + "-macos"
            require(targets and arch in targets[1].replace(",", " ").split(), f"{path} lacks {arch}")
            libraries.add(Path(path).name)
        require(cmd not in (0x8000001c, 0x27), "unexpected rpath or dyld environment")
        if cmd in (0x32, 0x80000028, 14, 29):
            require(cmd not in commands, "duplicate mandatory command")
            commands[cmd] = raw
    require(pos == 32+size, "load command size")
    platform, minimum, sdkver = struct.unpack_from("<III", commands[0x32], 8)
    require(platform == 1 and minimum == MIN_OS and sdkver >= minimum, "macOS deployment target")
    version = json.loads((sdk / "SDKSettings.json").read_text())["Version"]
    require(version == f"{sdkver >> 16}.{sdkver >> 8 & 255}", "SDK version mismatch")
    require(string(commands[14], 12) == "/usr/lib/dyld", "wrong dynamic loader")
    entry = struct.unpack_from("<Q", commands[0x80000028], 8)[0]
    start, length, prot = segments["__TEXT"]
    require(start == 0 and prot == 5 and pos <= entry < length, "invalid entry point")
    offset, n = struct.unpack_from("<II", commands[29], 8)
    start, length, _ = segments["__LINKEDIT"]
    require(start <= offset and start+length == offset+n == len(data), "signature outside __LINKEDIT")
    require({"AppKit", "Metal", "OpenGL", "libSystem.B.dylib"} <= libraries, "missing graphics/system libraries")
    pages = signature(data, offset, n, info, resources)
    print(f"OK {CPUS[cpu][0]} macOS 11.0, SDK {sdkver >> 16}.{sdkver >> 8 & 255}, {len(libraries)} libraries, {pages} signed pages")


def universal(binary, info, resources, sdk):
    data = memoryview(binary)
    require(struct.unpack_from(">II", data) == (0xcafebabe, 2), "expected Universal 2")
    seen = set()
    ranges = []
    for i in range(2):
        cpu, sub, offset, length, align = struct.unpack_from(">5I", data, 8+20*i)
        require(cpu in CPUS and cpu not in seen and sub & 0xffffff == CPUS[cpu][1], "wrong CPU or subtype")
        require(offset >= 48 and 12 <= align <= 30 and offset % (1 << align) == 0, "fat slice alignment")
        seen.add(cpu)
        ranges.append((offset, offset+length))
        check_slice(region(data, offset, length), cpu, sub, info, resources, sdk)
    ranges.sort()
    require(ranges[0][1] <= ranges[1][0] and ranges[1][1] == len(data), "overlap or trailing data")


def check(archive, sdk, checksum=True):
    digest = sha256(archive.read_bytes()).hexdigest()
    if checksum:
        expected = Path(str(archive)+".sha256").read_text().split()
        require(expected == [digest, archive.name], "ZIP SHA-256 or filename mismatch")
    with zipfile.ZipFile(archive) as z, tempfile.TemporaryDirectory() as tmp:
        names = set()
        entries = {}
        require(sum(i.file_size for i in z.infolist()) <= 512 << 20, "unexpected package size")
        for item in z.infolist():
            path = item.filename.rstrip("/")
            key = unicodedata.normalize("NFD", path).casefold()
            require(key not in names and "\\" not in path and not set(path.split("/")) & {"", ".", ".."}, f"unsafe/duplicate path {path}")
            names.add(key)
            mode = item.external_attr >> 16
            require(not mode & 0o6002, f"unsafe permissions {path}")
            if item.is_dir():
                require(stat.S_ISDIR(mode) and (path+"/").startswith("GrazySAI.app/"), f"directory {path}")
                continue
            if path == "START-HERE.html":
                require(stat.S_ISREG(mode) and not mode & 0o111, "first launch guide permissions")
                require(z.read(item) == (ROOT/"docs"/path).read_bytes(), "outdated first launch guide")
                continue
            require(path.startswith(PREFIX) and stat.S_ISREG(mode), f"unexpected file {path}")
            name = path[len(PREFIX):]
            require(bool(mode & 0o111) == (name == "MacOS/GrazySAI"), f"executable bit {path}")
            entries[name] = z.read(item)
        require(z.testzip() is None, "ZIP CRC")
        info = entries.pop("Info.plist")
        manifest = entries.pop("_CodeSignature/CodeResources")
        binary = entries.pop("MacOS/GrazySAI")
        version = re.search(r'^version = "([\d.]+)"', (ROOT/"Cargo.toml").read_text(), re.M)[1]
        plist = plistlib.loads(info)
        required = dict(CFBundleIdentifier=IDENT, CFBundleExecutable="GrazySAI", CFBundleName="GrazySAI",
                        CFBundlePackageType="APPL", CFBundleVersion=version, CFBundleShortVersionString=version,
                        LSMinimumSystemVersion="11.0", CFBundleIconFile="GrazySAI.icns", NSHighResolutionCapable=True)
        for field, value in required.items():
            require(plist.get(field) == value, f"Info.plist {field}")
        icon = entries["Resources/GrazySAI.icns"]
        png = (ROOT/"assets/grazysai.png").read_bytes()
        require(icon == struct.pack(">4sI4sI", b"icns", len(png)+16, b"ic08", len(png)+8)+png, "icon mismatch")
        docs = Path(tmp)/"Documentation"
        subprocess.run([sys.executable, str(ROOT/"tools/package-docs.py"), str(docs)], check=True)
        expected = {"Resources/Documentation/"+p.relative_to(docs).as_posix(): p.read_bytes()
                    for p in docs.rglob("*") if p.is_file()}
        require(len(list(docs.glob("*/manual.md"))) == 10, "missing translated manuals")
        require("start-here.html" in names, "missing first launch guide")
        guide = z.read("START-HERE.html").decode("utf-8")
        runpy.run_path(str(ROOT/"tools/macos-guide.py"))["validate"](guide, True)
        expected.update({"Resources/LICENSE": (ROOT/"LICENSE").read_bytes(), "Resources/GrazySAI.icns": icon})
        require(entries == expected, "unexpected, missing or outdated bundle resources")
        seal = plistlib.loads(manifest)
        require(seal["files2"].keys() == seal["files"].keys() == entries.keys(), "unsealed resources")
        for name, payload in entries.items():
            require(seal["files2"][name]["hash2"] == sha256(payload).digest()
                    and seal["files"][name] == sha1(payload).digest(), f"resource signature {name}")
        universal(binary, info, manifest, sdk)
        print(f"OK GrazySAI {version}, {len(entries)} resources, 10 manuals, 10 first launch translations, ZIP SHA-256 {digest}")
        print("AD HOC ONLY — no Developer ID, notarization or macOS runtime test.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--sdk", type=Path, default=ROOT/"target/mac-build/MacOSX15.2.sdk")
    try:
        args = parser.parse_args()
        check(args.archive, args.sdk)
    except (OSError, ValueError, KeyError, struct.error, zipfile.BadZipFile, subprocess.CalledProcessError) as error:
        sys.exit(f"macOS check FAILED — {error}")
