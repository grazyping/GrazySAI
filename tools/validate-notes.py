import re
import sys
from pathlib import Path

version, filename = sys.argv[1:]
text = Path(filename).read_text(encoding="utf8").strip()
langs = "Русский English Українська Deutsch Français Español Português 日本語 简体中文 한국어".split()
sections = re.split(r"(?m)^## ([^\n]+)\n", text)
if sections[0].strip() != f"**GrazySAI {version}**" or sorted(sections[1::2]) != sorted(langs):
    raise SystemExit("Проверьте версию и заголовки десяти языков")
for name, content in zip(sections[1::2], sections[2::2]):
    if not content.strip() or re.search(r"(?m)^- <.*>|X\.Y\.Z", content):
        raise SystemExit(f"Незаполненная секция {name}")
