#!/usr/bin/env bash
# Roda DENTRO do contêiner: instala tudo de verdade e repete, exigindo zero mudanças.
set -euo pipefail
[[ -f /.dockerenv && $(id -un) == dev ]] || { echo "Só roda no contêiner de teste" >&2; exit 1; }
python3 - <<'P'
import json
p = json.load(open("/opt/setup/config/primary.example.json"))
p["git"].update(name="Pessoa Teste", email="principal@example.com")
p["workspace"]["areas"][2].update(gitName="Pessoa Teste", gitEmail="empresa@example.com")
json.dump(p, open("/tmp/perfil.json", "w"))
json.dump({"models": [{"name": m["name"]} for m in p["ollama"]["models"]]}, open("/tmp/tags.json", "w"), separators=(",", ":"))
P
python3 - <<'P' &
import http.server
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        self.send_response(200); self.end_headers(); self.wfile.write(open("/tmp/tags.json", "rb").read())
http.server.HTTPServer(("127.0.0.1", 11434), H).serve_forever()
P
run() { /opt/setup/components/linux/setup.sh --profile /tmp/perfil.json "$@"; }
# Tudo o que importa no sistema, menos logs do próprio setup e caches
snapshot() {
  { dpkg-query -W; getent group docker; sudo find /etc /usr/local "$HOME" -xdev \( -path "$HOME/.local/state/setup-dev-ia" -o -path "$HOME/.cache" -o -path "$HOME/.npm" \) -prune \
      -o \( -type f -o -type l \) -printf '%p %s %T@ %l\n' | sort; }
}
echo "=== chave SSH (com terminal)"; run --apply --only packages
# As pausas esperam o ssh-keygen pedir a senha
{ sleep 4; echo; sleep 1; echo; sleep 2; } | script -qec "/opt/setup/components/linux/setup.sh --profile /tmp/perfil.json --apply --only ssh" /dev/null
for try in 1 2 3; do
  # Só uma queda de rede justifica repetir; o setup deve retomar de onde parou
  echo "=== 1a execução (tentativa $try)"; code=0; run --apply < /dev/null || code=$?
  [[ $code -ne 0 ]] || break
done
[[ $code -eq 0 ]]
snapshot > /tmp/antes
echo "=== 2a execução"; run --apply < /dev/null | tee /tmp/segunda
grep -q 'Resumo: 0 alterado(s), 0 pendente(s), 0 com erro' /tmp/segunda
snapshot > /tmp/depois; diff /tmp/antes /tmp/depois
echo "=== --verify e --dry-run no sistema pronto"
for mode in --verify --dry-run; do run $mode < /dev/null | tail -1; done
snapshot > /tmp/leitura; diff /tmp/depois /tmp/leitura && echo "LEITURA: 0 arquivos alterados"
echo "=== conferências"
! grep -rqE 'example\.com|Pessoa Teste' ~/.local/state/setup-dev-ia/logs || { echo "dado pessoal no log"; exit 1; }
[[ $(stat -c %a ~/.local/state/setup-dev-ia/logs/*.log | sort -u) == 600 ]]
mkdir -p ~/projetos/trabalho/x ~/projetos/pessoal/x; git init -q ~/projetos/trabalho/x; git init -q ~/projetos/pessoal/x
[[ $(git -C ~/projetos/trabalho/x config user.email) == empresa@example.com ]]
[[ $(git -C ~/projetos/pessoal/x config user.email) == principal@example.com ]]
bash -ic 'pwd; for c in node claude codex agy gh glab lazygit lazydocker rag-local; do command -v $c; done' 2>/dev/null
jq -c .runtimes /etc/docker/daemon.json; tail -8 ~/.bashrc; head -12 ~/projetos/AGENTS.md; ls -l ~/projetos
echo "IDEMPOTENTE: 2a execução sem mudanças"
