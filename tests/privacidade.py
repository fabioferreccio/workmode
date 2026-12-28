#!/usr/bin/env python3
"""Confere se commits, tags, arquivos e texto de PR não expõem ninguém. Diz onde está o problema, nunca o valor achado.

Uso: privacidade.py <commit, tag ou intervalo>... [--evento arquivo.json] [--termos arquivo]
  --evento  evento do GitHub Actions: confere também o título e a descrição do PR
  --termos  arquivo fora do repositório com nomes e e-mails, um por linha, que não podem aparecer
"""
import argparse, json, re, subprocess, sys

NOREPLY = re.compile(r"(\d+\+)?[A-Za-z0-9-]+(\[bot\])?@users\.noreply\.github\.com|noreply@github\.com")
EMAIL = re.compile(rb"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}")
ALLOWED = re.compile(rb"(?:.*@(?:[a-z0-9-]+\.)*example\.(?:com|org)|git@github\.com|.*@users\.noreply\.github\.com|noreply@github\.com)", re.I)
CREDIT = re.compile(r"co-authored-by|generated (?:with|by)|gerado (?:com|por) ia|🤖|\b(?:claude|codex|gemini|openai|anthropic|copilot|chatgpt)\b", re.I)


def git(*args, data=None):
    return subprocess.run(["git", *args], input=data, capture_output=True, check=True).stdout


def check(refs, event, terms):
    problems = []
    named = lambda data: any(term in data.lower() for term in terms)

    def text(where, value):
        if CREDIT.search(value):
            problems.append(f"{where}: crédito ou menção a ferramenta de IA")
        if named(value.encode()) or any(not ALLOWED.fullmatch(mail) for mail in EMAIL.findall(value.encode())):
            problems.append(f"{where}: nome ou e-mail pessoal")

    commits = git("rev-list", *refs).decode().split()
    if not commits:
        sys.exit("privacidade: nenhum commit para conferir")
    for commit in commits:
        author, committer, names, message = git("show", "-s", "--format=%ae%x00%ce%x00%an%n%cn%x00%B", commit).decode().split("\0", 3)
        for role, mail in (("autor", author), ("committer", committer)):
            if not NOREPLY.fullmatch(mail):
                problems.append(f"commit {commit[:7]}: e-mail de {role} fora do noreply")
        if named(names.encode()):
            problems.append(f"commit {commit[:7]}: nome pessoal em autor ou committer")
        text(f"commit {commit[:7]}: mensagem", message)

    for line in git("for-each-ref", "--format=%(objecttype) %(objectname) %(refname:short)", "refs/tags").decode().splitlines():
        kind, tag, name = line.split(" ", 2)
        if kind == "tag" and git("rev-parse", tag + "^{commit}").decode().strip() in commits:
            header, _, message = git("cat-file", "tag", tag).decode().partition("\n\n")
            tagger = re.search(r"^tagger (.*) <(.*)> ", header, re.M)
            if not NOREPLY.fullmatch(tagger[2]):
                problems.append(f"tag {name}: e-mail fora do noreply")
            if named(tagger[1].encode()):
                problems.append(f"tag {name}: nome pessoal")
            text(f"tag {name}: mensagem", message)

    # Todo arquivo que existiu em algum desses commits, mesmo que já apagado
    paths = dict(line.split(" ", 1) for line in git("rev-list", "--objects", *refs).decode().splitlines() if " " in line)
    kinds = git("cat-file", "--batch-check=%(objectname) %(objecttype)", data="\n".join(paths).encode()).decode()
    for blob in (line.split()[0] for line in kinds.splitlines() if line.endswith(" blob")):
        for number, line in enumerate(git("cat-file", "blob", blob).split(b"\n"), 1):
            if named(line) or any(not ALLOWED.fullmatch(mail) for mail in EMAIL.findall(line)):
                problems.append(f"{paths[blob]}:{number}: nome ou e-mail pessoal")
        if named(paths[blob].encode()):
            problems.append("um caminho de arquivo tem nome pessoal")

    if event and (pull := json.load(open(event, encoding="utf-8")).get("pull_request")):
        text("título do PR", pull["title"])
        text("descrição do PR", pull["body"] or "")
    return len(commits), list(dict.fromkeys(problems))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("refs", nargs="+")
    parser.add_argument("--evento")
    parser.add_argument("--termos")
    options = parser.parse_args()
    terms = [t.strip().lower().encode() for t in open(options.termos, encoding="utf-8") if t.strip()] if options.termos else []
    total, problems = check(options.refs, options.evento, terms)
    if problems:
        print(*problems, sep="\n")
        sys.exit(f"privacidade: {len(problems)} problema(s)")
    print(f"privacidade: OK ({total} commits)")
