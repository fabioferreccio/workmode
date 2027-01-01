#!/usr/bin/env python3
"""Etapas de um lançamento que não dependem do GitHub. Passo a passo: docs/guias/versionamento.md.

Uso: lancar.py conferir [tag]                 VERSION, CHANGELOG e tag dizem o mesmo número
     lancar.py notas                          seção da versão atual no CHANGELOG
     lancar.py licencas <alvo do Rust>        avisos de licença de tudo que entra no executável
     lancar.py zip <workmode.exe> <licenças> <pasta de saída>
     lancar.py limpo <arquivo>...             nenhum traz caminho de pasta de usuário
     lancar.py icones <arquivo .ico> <pasta>  cada tamanho vira um PNG, nas pastas que o Linux espera
     lancar.py somas <pasta>                  escreve SHA256SUMS
"""
import hashlib, json, os, re, struct, subprocess, sys, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Em UTF-8 e em UTF-16, que é como o Windows guarda parte dos textos
USER_FOLDER = re.compile(rb"(?i)[a-z]:[\\/]+users[\\/]+[^\\/\0]|/home/[^/\0]|/Users/[^/\0]")


def version():
    return (ROOT / "VERSION").read_text(encoding="utf-8").strip()


def git(*args):
    return subprocess.run(["git", "-C", ROOT, *args], capture_output=True, text=True, check=True).stdout.strip()


def check(tag=None):
    if not notes():
        sys.exit(f"o CHANGELOG.md não tem notas para {version()}")
    if tag:
        if tag != f"v{version()}":
            sys.exit(f"a tag {tag} não corresponde ao VERSION, que é {version()}")
        if git("cat-file", "-t", f"refs/tags/{tag}") != "tag":
            sys.exit(f"a tag {tag} não é anotada")
        if subprocess.run(["git", "-C", ROOT, "merge-base", "--is-ancestor", f"{tag}^{{commit}}", "origin/main"]).returncode:
            sys.exit(f"a tag {tag} não está na main")
    print(f"lançamento: OK ({version()})")


def notes():
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    found = re.search(rf"^## \[{re.escape(version())}\][^\n]*\n(.*?)(?=^## \[|\Z)", text, re.M | re.S)
    return found[1].strip() if found else ""


def licenses(target):
    command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
    data = json.loads(subprocess.run(command, cwd=ROOT, capture_output=True, check=True).stdout)
    used = {node["id"] for node in data["resolve"]["nodes"]}
    texts, silent = {}, []
    for package in sorted((p for p in data["packages"] if p["id"] in used and p["source"]), key=lambda p: p["name"]):
        name = f"{package['name']} {package['version']} ({package['license'] or 'ver arquivo'})"
        files = [f for f in sorted(Path(package["manifest_path"]).parent.iterdir())
                 if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)", f.name)]
        for file in files:
            texts.setdefault(file.read_text(encoding="utf-8", errors="replace").strip(), []).append(name)
        if not files:
            silent.append(name)
    line = "=" * 80
    print("O Workmode usa os componentes abaixo. Cada texto vale para os componentes listados acima dele.\n"
          "O código-fonte de cada um, sem alterações, está em https://crates.io/crates/NOME/VERSÃO.")
    for text, names in texts.items():
        print(f"\n{line}\n" + "\n".join(dict.fromkeys(names)) + f"\n{line}\n{text}")
    if silent:
        print(f"\n{line}\nComponentes que declaram a licença sem incluir o texto:\n{line}\n" + "\n".join(silent))


def pack(exe, notices, folder):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    target = folder / f"workmode-{version()}-windows-x64.zip"
    content = {"workmode.exe": exe, "LICENSE.txt": ROOT / "LICENSE", "LICENCAS-DE-TERCEIROS.txt": notices}
    content |= {f"config/{p.name}": p for p in sorted((ROOT / "config").glob("*.example.json"))}
    # O "workmode setup" procura esta pasta ao lado do programa
    scripts = [ROOT / "setup.ps1", ROOT / "schema" / "profile.schema.json"]
    scripts += [p for p in sorted((ROOT / "components").rglob("*")) if p.is_file() and "__pycache__" not in p.parts]
    content |= {f"setup/{p.relative_to(ROOT).as_posix()}": p for p in scripts}
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as package:
        for name, source in content.items():
            # Data fixa: o mesmo conteúdo gera sempre o mesmo arquivo
            package.writestr(zipfile.ZipInfo(f"workmode-{version()}/{name}", (1980, 1, 1, 0, 0, 0)), Path(source).read_bytes(),
                             zipfile.ZIP_DEFLATED)
    print(target)


def clean(*files):
    for file in files:
        data = Path(file).read_bytes()
        if USER_FOLDER.search(data) or USER_FOLDER.search(data[::2]) or USER_FOLDER.search(data[1::2]):
            sys.exit(f"{os.path.basename(file)}: tem caminho de pasta de usuário")
    print(f"caminhos: OK ({len(files)} arquivos)")


def icons(source, folder):
    data = Path(source).read_bytes()
    for i in range(struct.unpack_from("<H", data, 4)[0]):
        width, size, start = struct.unpack_from("<B7xII", data, 6 + 16 * i)
        side = width or 256  # no formato .ico, 0 quer dizer 256
        image = data[start:start + size]
        if not image.startswith(b"\x89PNG"):
            sys.exit(f"o ícone de {side} pixels não é PNG")
        # O tema padrão do Linux não tem pasta para 20 pixels
        if side == 20:
            continue
        target = Path(folder) / f"{side}x{side}" / "apps" / "workmode.png"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(image)


def sums(folder):
    files = sorted(p for p in Path(folder).iterdir() if p.name != "SHA256SUMS")
    if not files:
        sys.exit("nenhum arquivo para somar")
    lines = [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in files]
    (Path(folder) / "SHA256SUMS").write_text("".join(lines), encoding="utf-8", newline="\n")
    print(f"SHA256SUMS: {len(files)} arquivos")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    commands = {"conferir": check, "notas": lambda: print(notes()), "licencas": licenses, "zip": pack, "limpo": clean, "icones": icons,
                "somas": sums}
    try:
        command, arguments = commands[sys.argv[1]], sys.argv[2:]
    except (IndexError, KeyError):
        sys.exit(__doc__)
    command(*arguments)
