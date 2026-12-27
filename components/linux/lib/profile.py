#!/usr/bin/env python3
"""Lê e valida o perfil JSON (subconjunto de JSON Schema usado em schema/profile.schema.json).

Uso: profile.py <perfil> check | get <caminho.com.pontos> | areas | skills | render <modelo> <raiz>
"""
import json, re, sys
from pathlib import Path

TYPES = {"object": dict, "array": list, "string": str, "boolean": bool, "integer": int}


def validate(value, schema, path="perfil"):
    kind = schema.get("type")
    if kind and (not isinstance(value, TYPES[kind]) or (kind == "integer" and isinstance(value, bool))):
        return [f"{path}: esperado {kind}"]
    errors = []
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{path}: use um destes valores: {', '.join(map(str, schema['enum']))}")
    if "pattern" in schema and not re.fullmatch(schema["pattern"].removeprefix("^").removesuffix("$"), value):
        errors.append(f"{path}: formato inválido")
    if value.__class__ is int and not schema.get("minimum", value) <= value <= schema.get("maximum", value):
        errors.append(f"{path}: fora do intervalo permitido")
    if isinstance(value, dict):
        props, extra = schema.get("properties", {}), schema.get("additionalProperties", True)
        errors += [f"{path}.{k}: campo obrigatório ausente" for k in schema.get("required", []) if k not in value]
        names = schema.get("propertyNames", {}).get("pattern")
        for k, v in value.items():
            if names and not re.search(names, k):
                errors.append(f"{path}.{k}: nome não permitido")
            if k in props:
                errors += validate(v, props[k], f"{path}.{k}")
            elif extra is False:
                errors.append(f"{path}.{k}: campo desconhecido")
            elif isinstance(extra, dict):
                errors += validate(v, extra, f"{path}.{k}")
    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0):
            errors.append(f"{path}: lista vazia")
        for i, v in enumerate(value):
            errors += validate(v, schema.get("items", {}), f"{path}[{i}]")
    return errors


def check(profile, schema):
    errors = validate(profile, schema)
    if not errors and profile["mode"] == "secondary" and profile["ollama"]["port"] == 11434:
        errors.append("perfil.ollama.port: a conta secundária não pode usar a 11434, que é da principal")
    return errors


def main(argv):
    path, command, *args = argv
    profile = json.loads(Path(path).read_text(encoding="utf-8-sig"))
    if command == "check":
        schema = json.loads((Path(__file__).parents[3] / "schema/profile.schema.json").read_text(encoding="utf-8"))
        errors = check(profile, schema)
        print("\n".join(errors), end="\n" if errors else "")
        return 1 if errors else 0
    if command == "get":
        value = profile
        for key in args[0].split("."):
            value = value[key]
        print(str(value).lower() if isinstance(value, bool) else value)
    elif command == "models":
        print("\n".join(m["name"] for m in profile["ollama"]["models"]))
    elif command == "areas":
        for a in profile["workspace"]["areas"]:
            print("\x1f".join([a["name"], a.get("gitName", ""), a.get("gitEmail", "")]))
    elif command == "skills":
        for s in profile["linux"]["skills"]:
            print(s["name"], s["repo"], s["ref"])
    elif command == "render":
        text, root, work = Path(args[0]).read_text(encoding="utf-8"), args[1], profile["workspace"]
        areas = "\n".join(f"- `{root}/{a['name']}`: {a['description']}." for a in work["areas"])
        for key, value in {"company": work["company"], "boardOwner": work["boardOwner"], "root": root, "areas": areas}.items():
            text = text.replace("{{" + key + "}}", value)
        print(text, end="")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError, KeyError, IndexError) as err:
        print(f"Perfil inválido ou ilegível: {type(err).__name__}: {err}", file=sys.stderr)
        sys.exit(1)
