#!/usr/bin/env python3
"""Confere links relativos dos .md e se todo componente está na referência."""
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

reference = (root / "docs/referencia/perfil-e-componentes.md").read_text(encoding="utf-8")
names = {p.stem for p in (root / "components").glob("*/*/*") if p.parent.name in ("steps", "machine", "user")}
errors += [f"componente fora da referência: {n}" for n in sorted(names) if f"`{n}`" not in reference]

print(*errors, sep="\n", end="\n" if errors else "")
if not links or not names:
    sys.exit("nada foi conferido")
if errors:
    sys.exit(1)
print(f"documentação: OK ({links} links, {len(names)} componentes)")
