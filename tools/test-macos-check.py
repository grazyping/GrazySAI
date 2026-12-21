"""Mutation checks on copies in memory. The input ZIP stays untouched."""
from contextlib import redirect_stdout
import io
from pathlib import Path
import runpy
import struct
import sys
from zipfile import ZipFile

check = runpy.run_path(str(Path(__file__).with_name("check-macos.py")))
sdk = Path(sys.argv[2])
base = check["PREFIX"]
with ZipFile(sys.argv[1]) as archive:
    binary = bytearray(archive.read(base+"MacOS/GrazySAI"))
    plist = archive.read(base+"Info.plist")
    manifest = archive.read(base+"_CodeSignature/CodeResources")


def verify(info=plist, seal=manifest):
    with redirect_stdout(io.StringIO()):
        check["universal"](binary, info, seal, sdk)


def reject(label, reason, **kwargs):
    try:
        verify(**kwargs)
    except ValueError as error:
        if reason not in str(error):
            raise
        print("Rejected:", label)
    else:
        raise RuntimeError("missed corruption: " + label)


verify()
reject("Info.plist", "special slot 1", info=plist+b" ")
reject("CodeResources", "special slot 3", seal=manifest+b" ")
for index in range(2):
    cpu, _, offset, _, _ = struct.unpack_from(">5I", binary, 8 + index*20)
    arch = check["CPUS"][cpu][0]
    for pos, label, reason in [
        (8 + index*20, "architecture", "wrong CPU"),
        (offset+16_384, "code", "signature mismatch on page"),
        (offset+24+2, "PIE", "PIE"),
    ]:
        mask = 32 if label == "PIE" else 1
        binary[pos] ^= mask
        reject(arch+" "+label, reason)
        binary[pos] ^= mask
verify()

guide = runpy.run_path(str(Path(__file__).with_name("macos-guide.py")))
page = guide["render"]("-")
signed = guide["render"]("test identity")
if "ad hoc" in signed:
    raise RuntimeError("incorrect signing mode in guide")
for label, damaged in [
    ("missing step", page.replace("<li>", "", 1)),
    ("missing warning", page.replace("Gatekeeper", "", 1)),
    ("broken language link", page.replace('#uk"', '#en"', 1)),
    ("incorrect signing mode", signed),
]:
    try:
        guide["validate"](damaged, True)
    except ValueError:
        print("Rejected:", label)
    else:
        raise RuntimeError("missed guide error: " + label)
