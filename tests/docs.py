#!/usr/bin/env python3
"""Confere os links relativos dos .md."""
import re, sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
errors, links = [], 0
for page in sorted(root.rglob("*.md")):
    text = re.sub(r"```.*?```", "", page.read_text(encoding="utf-8"), flags=re.S)
    for target in re.findall(r"\]\(([^)\s]+)\)", text):
        if re.match(r"[a-z]+:|#", target):
            continue
        links += 1
        if not (page.parent / target.split("#")[0]).exists():
            errors.append(f"{page.relative_to(root)}: link quebrado: {target}")

print(*errors, sep="\n", end="\n" if errors else "")
if not links:
    sys.exit("nada foi conferido")
if errors:
    sys.exit(1)
print(f"documentação: OK ({links} links)")
