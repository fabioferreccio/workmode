#!/usr/bin/env python3
"""Confere se pasta, lista e referência trazem os mesmos componentes, e se cada um segue o padrão: cabeçalho, `check` que só lê, uma porta para
alterar. Uso: componentes.py [raiz]"""
import re, sys
from pathlib import Path

HEADER = re.compile(r"# (?P<what>[^.].*?)\. Depende de: (?P<needs>[a-z, -]+)\. Administrador: (?:sim|não)\.")
# Só conferem: quem resolve é outro componente
READ_ONLY = {"ollama-link"}


def listed(root):
    """Os nomes na ordem em que rodam: os do Windows e os do Linux."""
    setup = (root / "setup.ps1").read_text(encoding="utf-8-sig")
    windows = {folder: re.findall(r"'([\w-]+)'", names) for names, folder in re.findall(r"foreach \(\$name in ([^)]+)\).*?windows\\(\w+)", setup)}
    linux = re.search(r"^COMPONENTS=\(([^)]+)\)", (root / "components/linux/setup.sh").read_text(encoding="utf-8"), flags=re.M)[1].split()
    return {"windows/machine": windows["machine"], "windows/user": windows["user"], "linux/steps": linux}


def parts(name, path, text):
    """O que consulta e o que altera."""
    if path.suffix == ".ps1":
        found = re.search(rf"^Register-Component -Name '{re.escape(name)}' -Scope \w+ -Check \{{(.*?)^\}} -Apply \{{(.*?)^\}}", text, flags=re.M | re.S)
        return found.groups() if found else None
    function = name.replace("-", "_")
    found = [re.search(rf"^{kind}_{function}\(\) \{{(.*?)(?:^\}}| \}}$)", text, flags=re.M | re.S) for kind in ("check", "apply")]
    return [one[1] for one in found] if all(found) else None


def main(root):
    errors, total = [], 0
    reference = (root / "docs/referencia/perfil-e-componentes.md").read_text(encoding="utf-8")
    documented = set(re.findall(r"`([\w-]+)`", reference.split("## Componentes")[1].split("\n\nDentro do")[0]))
    earlier = {"windows": set(), "linux": set()}
    for folder, names in listed(root).items():
        files = {path.stem: path for path in (root / "components" / folder).iterdir()}
        errors += [f"components/{folder}/{files[name].name}: fora da lista do setup" for name in sorted(files.keys() - set(names))]
        errors += [f"{name}: está na lista do setup e não em components/{folder}" for name in names if name not in files]
        before = earlier[folder.split("/")[0]]
        for name in (name for name in names if name in files):
            total += 1
            path, where = files[name], f"components/{folder}/{files[name].name}"
            text = path.read_text(encoding="utf-8-sig")
            if name not in documented:
                errors.append(f"{where}: fora de docs/referencia/perfil-e-componentes.md")
            header = HEADER.fullmatch(text.splitlines()[1 if path.suffix == ".sh" else 0])
            if not header:
                errors.append(f'{where}: falta o cabeçalho "# O que faz. Depende de: nada. Administrador: não."')
            elif header["needs"] != "nada" and (late := [need for need in header["needs"].split(", ") if need not in before]):
                errors.append(f"{where}: depende do que não roda antes: {', '.join(late)}")
            change = r"\bInvoke-Change\b" if path.suffix == ".ps1" else r"\bchange\b"
            if not (found := parts(name, path, text)):
                errors.append(f"{where}: falta consultar ou aplicar")
            elif re.search(change, found[0]):
                errors.append(f"{where}: a consulta altera")
            elif name not in READ_ONLY and not re.search(change, found[1]):
                errors.append(f"{where}: altera fora da porta única")
            before.add(name)
        documented -= set(names)
    errors += [f"docs/referencia/perfil-e-componentes.md: {name} não existe" for name in sorted(documented)]
    if not total:
        errors.append("nada foi conferido")
    if errors:
        print(*errors, sep="\n")
        return 1
    print(f"componentes: OK ({total})")
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]))
