"""Create the ZIP consumed by Krita's Python plugin importer."""
from pathlib import Path
import sys
import zipfile

root = Path(__file__).resolve().parents[1] / "plugins" / "krita"
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as archive:
    for name in ("grazysai_convert.desktop", "grazysai_convert/", "grazysai_convert/__init__.py"):
        archive.write(root / name, name)
