"""Prepare the offline guide for the selected signing mode."""
from pathlib import Path
import re
import runpy
import sys

ROOT = Path(__file__).resolve().parents[1]
LANG = runpy.run_path(str(ROOT / "tools/package-docs.py"))["LANG"]
BADGE = " <small>· ad hoc</small>"


def validate(page, adhoc):
    blocks = re.findall(r'<section id="([^"]+)" lang="\1">(.*?)</section>', page, re.S)
    if len(blocks) != len(LANG) or set(dict(blocks)) != set(LANG):
        raise ValueError("missing or duplicate guide section")
    for code, body in blocks:
        steps = re.findall(r"<li>(.*?)</li>", body, re.S)
        if (page.count(f'href="#{code}"') != 1 or len(steps) != 3
                or not all(step.strip() for step in steps)
                or "GrazySAI.app" not in steps[0] or "macOS" not in steps[1]
                or "GrazySAI" not in steps[2] or "Apple" not in body
                or not re.search(r"<aside>[^<]*Gatekeeper[^<]*</aside>", body)
                or body.count("ad hoc") != int(adhoc)):
            raise ValueError(f"incomplete first launch instructions for {code}")


def render(identity):
    page = (ROOT / "docs/START-HERE.html").read_text(encoding="utf-8")
    if identity != "-":
        page = page.replace(BADGE, "")
    validate(page, identity == "-")
    return page


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(render(sys.argv[2]), encoding="utf-8")
