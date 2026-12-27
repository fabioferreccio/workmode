#!/usr/bin/env python3
"""Imprime um arquivo de configuração com uma única mudança; o resto do texto fica igual.

Uso: textconf.py ini <arquivo> <secao> <chave> <valor>     (secao "" = topo, para TOML)
     textconf.py block <arquivo> <arquivo_com_o_bloco>
"""
import re, sys
from pathlib import Path

BEGIN, END = "# >>> setup-dev-ia >>>", "# <<< setup-dev-ia <<<"


def set_key(text, section, key, value):
    lines, current, insert = text.splitlines(), "", 0 if not section else None
    for i, line in enumerate(lines):
        header = re.fullmatch(r"\s*\[([^\]]+)\]\s*", line)
        if header:
            current = header[1].strip()
            if current == section:
                insert = i + 1
        elif current == section and re.match(rf"\s*{re.escape(key)}\s*=", line):
            lines[i] = f"{key}={value}" if section else f"{key} = {value}"
            break
    else:
        new = f"{key}={value}" if section else f"{key} = {value}"
        if insert is None:
            lines += ([""] if lines else []) + [f"[{section}]"]
            insert = len(lines)
        lines.insert(insert, new)
    return "\n".join(lines) + "\n"


def set_block(text, body):
    if text.count(BEGIN) != text.count(END) or text.count(BEGIN) > 1:
        raise SystemExit("Marcadores do bloco setup-dev-ia incompletos ou repetidos; corrija o arquivo à mão.")
    text = re.sub(rf"\n?{re.escape(BEGIN)}\n.*?{re.escape(END)}\n?", "", text, flags=re.S)
    if text and not text.endswith("\n"):
        text += "\n"
    return f"{text}\n{BEGIN}\n{body.strip()}\n{END}\n" if body.strip() else text


if __name__ == "__main__":
    kind, name, *rest = sys.argv[1:]
    old = Path(name).read_text(encoding="utf-8") if Path(name).exists() else ""
    print(set_key(old, *rest) if kind == "ini" else set_block(old, Path(rest[0]).read_text(encoding="utf-8")), end="")
