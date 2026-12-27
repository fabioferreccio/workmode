#!/usr/bin/env python3
"""Confere VERSION, CHANGELOG.md e a matriz de versão repetida em AGENTS.md e CONTRIBUTING.md.

Uso: versao.py [raiz do projeto]
"""
import re, sys
from datetime import date
from pathlib import Path

NUMBER = r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
GROUPS = {"Adicionado", "Alterado", "Obsoleto", "Removido", "Corrigido", "Segurança"}


def check_changelog(text, version):
    errors, last, last_day = [], None, None
    heads = re.findall(r"^## (.*)$", text, re.M)
    if not heads or heads[0] != "[Unreleased]" or heads.count("[Unreleased]") != 1:
        errors.append("CHANGELOG.md: [Unreleased] deve existir uma vez e ser a primeira seção")
    for head in (h for h in heads if h != "[Unreleased]"):
        match = re.fullmatch(rf"\[{NUMBER}\] - (\d{{4}}-\d\d-\d\d)", head)
        try:
            number, day = tuple(map(int, match.groups()[:3])), date.fromisoformat(match[4])
        except (AttributeError, TypeError, ValueError):
            errors.append(f"CHANGELOG.md: título inválido: {head}")
            continue
        if last is None and ".".join(map(str, number)) != version:
            errors.append(f"VERSION é {version}, mas a última versão do CHANGELOG.md é {'.'.join(map(str, number))}")
        if last and (number >= last or day > last_day):
            errors.append(f"CHANGELOG.md: {head} está fora de ordem")
        last, last_day = number, day
    if last is None:
        errors.append("CHANGELOG.md: nenhuma versão lançada")
    errors += [f"CHANGELOG.md: grupo desconhecido: {g}" for g in re.findall(r"^### (.*)$", text, re.M) if g not in GROUPS]
    return errors


def matrix(path):
    found = re.findall(r"<!-- matriz:inicio -->\n(.*?)<!-- matriz:fim -->", path.read_text(encoding="utf-8"), re.S)
    return found[0] if len(found) == 1 and found[0].strip() else None


def main(root):
    version = (root / "VERSION").read_text(encoding="utf-8").removesuffix("\n")
    errors = [] if re.fullmatch(NUMBER, version) else [f"VERSION: '{version}' não é MAJOR.MINOR.PATCH"]
    errors += check_changelog((root / "CHANGELOG.md").read_text(encoding="utf-8"), version)
    agents, contributing = matrix(root / "AGENTS.md"), matrix(root / "CONTRIBUTING.md")
    if agents is None or agents != contributing:
        errors.append("a matriz de versão deve existir e ser idêntica em AGENTS.md e CONTRIBUTING.md")
    if errors:
        print(*errors, sep="\n")
        return 1
    print(f"versão: OK ({version})")
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]))
