#!/usr/bin/env python3
"""Confere os links relativos dos .md e os caminhos citados nos guias de quem muda o código."""
import re, sys
from pathlib import Path

root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]
errors, links = [], 0
for page in sorted(root.rglob("*.md")):
    text = re.sub(r"```.*?```", "", page.read_text(encoding="utf-8"), flags=re.S)
    for target in re.findall(r"\]\(([^)\s]+)\)", text):
        if re.match(r"[a-z]+:|#", target):
            continue
        links += 1
        if not (page.parent / target.split("#")[0]).exists():
            errors.append(f"{page.relative_to(root)}: link quebrado: {target}")

# Um caminho entre crases, sem espaço nem "<nome>": vale a partir da pasta do guia ou da raiz
guides, paths = [*root.glob("AGENTS.md"), *root.glob("*/AGENTS.md"), *root.glob("docs/arquitetura/receitas.md")], 0
for guide in guides:
    for name in re.findall(r"`((?:[\w.-]+/)+(?:[\w.-]+\.\w+)?)`", guide.read_text(encoding="utf-8")):
        paths += 1
        if not (guide.parent / name).exists() and not (root / name).exists():
            errors.append(f"{guide.relative_to(root)}: caminho que não existe: {name}")

print(*errors, sep="\n", end="\n" if errors else "")
if not links or not paths:
    sys.exit("nada foi conferido")
if errors:
    sys.exit(1)
print(f"documentação: OK ({links} links, {paths} caminhos)")
