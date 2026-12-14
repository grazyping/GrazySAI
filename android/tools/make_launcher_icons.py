#!/usr/bin/env python3
"""Generate Android launcher icons from assets/grazysai.svg.

The Android build needs mipmap resources; the desktop icon is a runtime SVG.
Run this once after changing the SVG and commit the generated resources:

    python android/tools/make_launcher_icons.py

Requires Pillow and the resvg CLI (``cargo install resvg --version 0.45.1``).
"""

from __future__ import annotations

import os
import shutil
import subprocess
import io
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SVG = ROOT / "assets/grazysai.svg"
RES = ROOT / "android/app/src/main/res"

DENSITIES = {
    "mdpi": 1.0,
    "hdpi": 1.5,
    "xhdpi": 2.0,
    "xxhdpi": 3.0,
    "xxxhdpi": 4.0,
}

LEGACY_DP = 48
ADAPTIVE_DP = 108
SAFE_ZONE_DP = 72
SOURCE_PX = 1024


def find_resvg() -> str:
    candidates = [
        os.environ.get("RESVG"),
        shutil.which("resvg"),
        ROOT / "target/resvg-tool/bin/resvg.exe",
        ROOT / "target/resvg-tool/bin/resvg",
    ]
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return str(candidate)
    raise SystemExit(
        "resvg CLI not found; install it with "
        "`cargo install resvg --version 0.45.1` or set RESVG"
    )


def render_source() -> Image.Image:
    resvg = find_resvg()
    result = subprocess.run(
        [resvg, "-w", str(SOURCE_PX), str(SVG), "-c"],
        check=True,
        capture_output=True,
    )
    return Image.open(io.BytesIO(result.stdout)).convert("RGBA")


def resize(image: Image.Image, size: int) -> Image.Image:
    return image.resize((size, size), Image.Resampling.LANCZOS)


def dominant_colour(image: Image.Image) -> tuple[int, int, int]:
    """The median colour of opaque pixels, used as the adaptive background."""
    sample = image.resize((64, 64), Image.Resampling.LANCZOS)
    raw = sample.tobytes()
    opaque = [
        (raw[i], raw[i + 1], raw[i + 2])
        for i in range(0, len(raw), 4)
        if raw[i + 3] > 200
    ]
    if not opaque:
        return (0, 0, 0)
    channels = list(zip(*opaque))
    return tuple(sorted(channel)[len(channel) // 2] for channel in channels)  # type: ignore[return-value]


def foreground(source: Image.Image, canvas_px: int) -> Image.Image:
    artwork_px = round(SAFE_ZONE_DP * canvas_px / ADAPTIVE_DP)
    artwork = resize(source, artwork_px)
    canvas = Image.new("RGBA", (canvas_px, canvas_px), (0, 0, 0, 0))
    offset = (canvas_px - artwork_px) // 2
    canvas.paste(artwork, (offset, offset), artwork)
    return canvas


def main() -> None:
    source = render_source()
    res = RES
    anydpi = res / "mipmap-anydpi-v26"
    anydpi.mkdir(parents=True, exist_ok=True)

    for density, factor in DENSITIES.items():
        folder = res / f"mipmap-{density}"
        folder.mkdir(parents=True, exist_ok=True)
        resize(source, round(LEGACY_DP * factor)).save(folder / "ic_launcher.png")
        canvas_px = round(ADAPTIVE_DP * factor)
        foreground(source, canvas_px).save(folder / "ic_launcher_foreground.png")

    (anydpi / "ic_launcher.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/ic_launcher_background" />\n'
        '    <foreground android:drawable="@mipmap/ic_launcher_foreground" />\n'
        "</adaptive-icon>\n",
        encoding="utf-8",
    )

    red, green, blue = dominant_colour(source)
    (res / "values/ic_launcher_background.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<resources>\n"
        f'    <color name="ic_launcher_background">#{red:02X}{green:02X}{blue:02X}</color>\n'
        "</resources>\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    main()
