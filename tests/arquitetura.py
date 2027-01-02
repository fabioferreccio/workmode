#!/usr/bin/env python3
"""Confere as fronteiras do código Rust (decisão 0026): quem depende de quem, o que o núcleo não toca e onde há `unsafe`.

Uso: arquitetura.py [raiz do projeto]
"""
import re, sys, tomllib
from pathlib import Path

ALLOWED = {"core": set(), "platform": {"core"}, "cli": {"core", "platform"}, "app": {"core", "platform"}}
# O nome do pacote não é sempre o da pasta
PACKAGES = {"workmode-core": "core", "workmode-platform": "platform", "workmode": "cli", "workmode-bandeja": "app"}
CORE_LIBRARIES = {"regex", "serde", "serde_json"}
CONTEXTS = {"environment", "memory", "preparation", "automation", "maintenance", "projects"}
SHARED = {"lib.rs", "ports.rs", "profile.rs", "text.rs"}
SYSTEM = r"(?:fs|process|net|env|os)"
TOUCHES = re.compile(rf"\bstd\s*::\s*(?:{SYSTEM}\b|\{{[^;]*?\b{SYSTEM}\b)|\bprintln!|\beprintln!|\bSystemTime\b|\bInstant\b")
UNSAFE = {"platform/src/apps.rs", "platform/src/disk.rs"}


def code(path):
    """O arquivo sem comentários, textos e testes: um exemplo citado não é uma violação."""
    text = path.read_text(encoding="utf-8")
    text = re.split(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*mod \w+ \{", text)[0]
    return re.sub(r"""'(?:\\.|[^'\\])'|"""r'//[^\n]*|r#".*?"#|"(?:\\.|[^"\\])*"', '""', text, flags=re.S)


def tables(manifest):
    yield manifest.get("dependencies", {})
    yield manifest.get("build-dependencies", {})
    for target in manifest.get("target", {}).values():
        yield target.get("dependencies", {})


def main(root):
    errors, files = [], 0
    for crate, allowed in ALLOWED.items():
        manifest = tomllib.loads((root / crate / "Cargo.toml").read_text(encoding="utf-8"))
        names = {name for table in tables(manifest) for name in table}
        for name in sorted(names & PACKAGES.keys()):
            if PACKAGES[name] not in allowed:
                errors.append(f"{crate}/Cargo.toml: {crate} não pode depender de {PACKAGES[name]}")
        if crate == "core":
            errors += [f"core/Cargo.toml: dependência nova no núcleo: {n}" for n in sorted(names - PACKAGES.keys() - CORE_LIBRARIES)]
        for path in sorted((root / crate / "src").rglob("*.rs")):
            name, files = path.relative_to(root).as_posix(), files + 1
            if name.endswith("_tests.rs"):
                continue
            source = code(path)
            if crate == "core" and (found := TOUCHES.search(source)):
                errors.append(f"{name}: o núcleo não toca no sistema: {' '.join(found[0].split())}")
            if name not in UNSAFE and re.search(r"\bunsafe\b", source):
                errors.append(f"{name}: unsafe fora de {' e '.join(sorted(UNSAFE))}")
    for path in sorted((root / "core/src").iterdir()):
        if path.name not in (CONTEXTS if path.is_dir() else SHARED):
            errors.append(f"core/src/{path.name}: no núcleo, cada arquivo fica na pasta do seu contexto: {', '.join(sorted(CONTEXTS))}")
    if not files:
        errors.append("nada foi conferido")
    if errors:
        print(*errors, sep="\n")
        return 1
    print(f"arquitetura: OK ({files} arquivos)")
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]))
