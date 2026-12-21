"""Assemble a new offline help directory from the translated source files."""
from pathlib import Path
import os
import re
import shutil
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
LANG = dict(en="English", ru="Русский", uk="Українська", de="Deutsch",
            fr="Français", es="Español", pt="Português", ja="日本語", zh="中文", ko="한국어")
TOPICS = ("manual", "36-plugins", "37-brushes-guide", "40-recording",
          "41-sai2-after-2017", "42-tablets", "43-systems")
LINK = re.compile(r'\]\(([^)]+)\)')


def sources():
    for code in LANG:
        yield ("README.md" if code == "en" else f"docs/readme/README.{code}.md"), f"{code}/README.md"
        for topic in TOPICS:
            src = f"docs/{topic}.md" if code == "ru" else f"docs/i18n/{topic}.{code}.md"
            yield src, f"{code}/{topic}.md"
    for topic in ("32-sai-comparison", "35-gsbrush-format"):
        yield f"docs/{topic}.md", f"ru/{topic}.md"
    yield "docs/screenshot.png", "media/screenshot.png"
    yield "LICENSE", "LICENSE"


def render(src, dest, paths):
    def rewrite(match):
        url = match[1]
        if url.startswith(("#", "https:", "http:", "mailto:")):
            return match[0]
        name, sep, anchor = url.partition("#")
        key = Path(os.path.normpath(src.parent / name)).as_posix()
        if key.startswith("plugins/examples"):
            return "](https://github.com/grazyping/GrazySAI/tree/main/" + key + ")"
        if key not in paths:
            raise ValueError(f"{src}: missing {url}")
        return "](" + os.path.relpath(paths[key], dest.parent).replace(os.sep, "/") + sep + anchor + ")"

    text = (ROOT / src).read_text(encoding="utf8")
    text = re.sub(r"(?im)^- .*?\([^()\n]*roadmap[^()\n]*\).*\n(?:  .*\n)*", "", text)
    if not text.strip() or "roadmap.md" in text.lower():
        raise ValueError(src)
    return LINK.sub(rewrite, text)


def build(output):
    paths = dict(sources())
    output.parent.mkdir(parents=True, exist_ok=True)
    if output.exists():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        base = Path(temp) / "Documentation"
        index = ["# GrazySAI", ""]
        for src, dst in paths.items():
            path = base / dst
            path.parent.mkdir(parents=True, exist_ok=True)
            if dst.endswith(".md"):
                content = render(Path(src), Path(dst), paths)
                path.write_text(content, encoding="utf8")
                if path.stem == "manual":
                    index.append(f"- [{LANG[path.parent.name]}]({dst})")
            else:
                shutil.copyfile(ROOT / src, path)
        (base / "README.md").write_text("\n".join(index) + "\n", encoding="utf8")
        base.rename(output)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
