#!/usr/bin/env bats
# Roda em contêiner (tests/run.sh). Comandos que alteram o sistema são trocados por falsos que só registram.

setup() {
  ROOT="$BATS_TEST_DIRNAME/../.."
  T="$BATS_TEST_TMPDIR"; export HOME="$T/home" CALLS="$T/calls" NVM_DIR="$T/home/.nvm"
  mkdir -p "$HOME" "$T/bin"; : > "$CALLS"
  for c in sudo apt-get npm npx curl systemctl usermod docker nvidia-ctk ssh-keygen; do
    printf '#!/bin/bash\necho "%s $*" >> "$CALLS"\nexit ${FAKE_EXIT:-0}\n' "$c" > "$T/bin/$c"; chmod +x "$T/bin/$c"
  done
  export PATH="$T/bin:$PATH"
  P="$T/perfil.json"; cp "$ROOT/config/primary.example.json" "$P"
}
edit() { jq "$1" "$P" > "$P.new" && mv "$P.new" "$P"; }
setup_sh() { run "$ROOT/components/linux/setup.sh" --profile "$P" "$@" < /dev/null; }
snapshot() { find "$HOME" -printf '%p %s %T@ %m %l\n' | sort | sha256sum; }
real_calls() { grep -vE '^(curl .*api/tags|(docker|nvidia-ctk|npm) --version|docker ps|systemctl is-enabled|sudo -n docker ps)' "$CALLS" || true; }

@test "--dry-run em sistema vazio: nenhum comando que altera e nenhum arquivo tocado" {
  edit '.git.name="A B"|.git.email="a@example.com"|.linux.codexDangerFullAccess=true'
  before=$(snapshot); setup_sh --dry-run
  [ "$status" -eq 2 ]; [ "$before" = "$(snapshot)" ]; [ -z "$(real_calls)" ]
  [[ "$output" == *"[simulação] instalar Node"* && "$output" != *"    -> "* ]]
}
@test "--verify é o padrão e não altera nada" {
  before=$(snapshot); setup_sh
  [ "$status" -eq 2 ]; [ "$before" = "$(snapshot)" ]; [ -z "$(real_calls)" ]
  [[ "$output" == *"modo verify"* && "$output" != *simulação* ]]
}
@test "todos os apply_ só chamam alterações através de change" {
  run python3 - "$ROOT" <<'PY'
import re, sys
from pathlib import Path
seen, bad = 0, []
words = r"\b(sudo|apt_\w+|npm_install|install\w*|mkdir|ln|cp|rm|tee|write_\w+|set_git|register_\w+|create_\w+|add_\w+|replace_\w+)\b"
for f in sorted(Path(sys.argv[1], "components/linux/steps").glob("*.sh")):
    body = re.search(r"^apply_\w+\(\) \{(.*?)^\}|^apply_\w+\(\) \{(.*?)\}$", f.read_text().replace("\\\n", ""), re.M | re.S)
    seen += 1
    for line in (body[1] or body[2]).splitlines():
        code = re.sub(r"\"[^\"]*\"", "", line)  # sem os textos
        if re.search(words, code.replace("sudo -n docker ps", "")) and "change " not in code: bad.append(f"{f.name}: {line}")
print(seen, *bad, sep="\n")
PY
  echo "$output"; [ "$output" = 20 ]
}
@test "workspace genérico: áreas e nomes vêm do perfil" {
  edit '.workspace={company:"Outra Empresa",boardOwner:"PMO",areas:[{name:"clientes",description:"entregas"}]}'
  setup_sh --apply --only workspace
  [ "$status" -eq 0 ]; [ -d "$HOME/projetos/clientes" ]; [ ! -e "$HOME/projetos/pessoal" ]
  grep -q 'Outra Empresa' "$HOME/projetos/AGENTS.md"; grep -q 'PMO' "$HOME/projetos/AGENTS.md"
  ! grep -q '{{' "$HOME/projetos/AGENTS.md"; [ "$(readlink "$HOME/projetos/CLAUDE.md")" = AGENTS.md ]
  setup_sh --apply --only workspace; [[ "$output" == *"0 alterado(s), 0 pendente(s)"* ]]
}
@test "workspace: AGENTS.md existente nunca é trocado" {
  mkdir -p "$HOME/projetos"; echo meu > "$HOME/projetos/AGENTS.md"
  setup_sh --apply --only workspace --overwrite workspace
  [ "$status" -eq 0 ]; [ "$(cat "$HOME/projetos/AGENTS.md")" = meu ]
}
@test "bashrc: bloco marcado, resto intacto, backup e segunda vez sem mudança" {
  printf 'alias x=y\nexport PATH="$HOME/.maestri/bin:$PATH"' > "$HOME/.bashrc"; cp "$HOME/.bashrc" "$T/orig"
  edit '.ollama.port=11435'
  setup_sh --apply --only shell; [ "$status" -eq 0 ]
  head -c "$(stat -c %s "$T/orig")" "$HOME/.bashrc" | cmp - "$T/orig"
  [ "$(grep -c 'maestri/bin' "$HOME/.bashrc")" -eq 1 ]; grep -qx 'export RAG_OLLAMA_PORT=11435' "$HOME/.bashrc"
  cmp "$T/orig" "$HOME"/.local/state/setup-dev-ia/backups/*"$HOME/.bashrc"
  before=$(sha256sum "$HOME/.bashrc"); setup_sh --apply --only shell; [ "$before" = "$(sha256sum "$HOME/.bashrc")" ]
  edit '.ollama.port=11434'; setup_sh --apply --only shell
  ! grep -q RAG_OLLAMA_PORT "$HOME/.bashrc"; [ "$(grep -c '>>> setup-dev-ia' "$HOME/.bashrc")" -eq 1 ]
}
@test "bashrc: linha acrescentada depois por outro instalador não gera mudança" {
  setup_sh --apply --only shell; echo 'export PATH="/home/x/.local/bin:$PATH"' >> "$HOME/.bashrc"
  before=$(sha256sum "$HOME/.bashrc"); setup_sh --apply --only shell
  [ "$status" -eq 0 ]; [[ "$output" == *"0 alterado(s)"* ]]; [ "$before" = "$(sha256sum "$HOME/.bashrc")" ]
}
@test "bashrc com marcador incompleto: erro, arquivo intacto" {
  printf 'a\n# >>> setup-dev-ia >>>\nb\n' > "$HOME/.bashrc"; before=$(sha256sum "$HOME/.bashrc")
  setup_sh --apply --only shell; [ "$status" -eq 1 ]; [ "$before" = "$(sha256sum "$HOME/.bashrc")" ]
}
@test "divergente: mantido sem --overwrite, trocado com backup quando autorizado" {
  mkdir -p "$HOME/.local/bin"; printf '#!/bin/sh\n' > "$HOME/.local/bin/rag-local"
  setup_sh --apply --only rag-local; [ "$status" -eq 2 ]; [ "$(wc -l < "$HOME/.local/bin/rag-local")" -eq 1 ]
  setup_sh --apply --only rag-local --overwrite rag-local; [ "$status" -eq 0 ]
  cmp "$HOME/.local/bin/rag-local" "$ROOT/components/linux/files/rag-local"
  [ "$(cat "$HOME"/.local/state/setup-dev-ia/backups/*"$HOME/.local/bin/rag-local")" = '#!/bin/sh' ]
}
@test "Codex sem sandbox só com opção explícita" {
  setup_sh --apply --only codex-config; [ "$status" -eq 0 ]; [ ! -e "$HOME/.codex/config.toml" ]
  mkdir -p "$HOME/.codex"; printf 'model = "x"\n\n[tui]\na = 1\n' > "$HOME/.codex/config.toml"
  edit '.linux.codexDangerFullAccess=true'; setup_sh --apply --only codex-config; [ "$status" -eq 0 ]
  [ "$(head -1 "$HOME/.codex/config.toml")" = 'sandbox_mode = "danger-full-access"' ]; grep -q '^model = "x"' "$HOME/.codex/config.toml"
}
@test "git: identidade por pasta, e nada pessoal na tela nem no log" {
  edit '.git.name="Nome Um"|.git.email="um@example.com"|.workspace.areas[2].gitEmail="dois@example.com"'
  setup_sh --apply --only git; [ "$status" -eq 0 ]
  [[ "$output" != *example.com* && "$output" != *"Nome Um"* ]]; ! grep -rq 'example.com' "$HOME/.local/state/setup-dev-ia/logs"
  mkdir -p "$HOME/projetos/trabalho/r"; git init -q "$HOME/projetos/trabalho/r"
  [ "$(git -C "$HOME/projetos/trabalho/r" config user.email)" = dois@example.com ]
  git config --global user.email outro@example.com
  setup_sh --apply --only git; [ "$status" -eq 2 ]; [ "$(git config --global user.email)" = outro@example.com ]
}
@test "ssh: chave existente é preservada; sem terminal não cria" {
  setup_sh --apply --only ssh; [ "$status" -eq 1 ]; [ -z "$(real_calls)" ]
  mkdir "$HOME/.ssh"; echo k > "$HOME/.ssh/id_ed25519"; setup_sh --apply --only ssh; [ "$status" -eq 0 ]; [ "$(cat "$HOME/.ssh/id_ed25519")" = k ]
}
@test "falha de um componente não interrompe os outros e sai com 1" {
  FAKE_EXIT=9 setup_sh --apply --only node,claude,workspace
  [ "$status" -eq 1 ]; [ -d "$HOME/projetos/pessoal" ]; [[ "$output" == *Falhou* ]]
}
@test "npm: pacote nativo incompleto é detectado e repetido" {
  cat > "$T/bin/npm" <<'C'
#!/bin/bash
echo "npm $*" >> "$CALLS"; n=$(grep -c 'install -g' "$CALLS")
printf '#!/bin/sh\n%s\n' "$([[ $n -ge ${GOOD_AT:-2} ]] && echo 'echo 0.180.0' || echo 'exit 1')" > "$(dirname "$0")/codex"; chmod +x "$(dirname "$0")/codex"
C
  setup_sh --apply --only codex; [ "$status" -eq 0 ]; [[ "$output" == *"Tentativa 1 de 3"* ]]; [ "$(grep -c 'install -g' "$CALLS")" -eq 2 ]
  rm "$T/bin/codex"; : > "$CALLS"; GOOD_AT=9 setup_sh --apply --only codex; [ "$status" -eq 1 ]; [ "$(grep -c 'install -g' "$CALLS")" -eq 3 ]
}
@test "versões: abaixo da mínima diverge; acima da testada é aceita" {
  mkdir -p "$HOME/.local/bin"; fake() { printf '#!/bin/sh\necho v%s\n' "$1" > "$HOME/.local/bin/node"; chmod +x "$HOME/.local/bin/node"; }
  fake 20.1.0; setup_sh --only node; [[ "$output" == *"[divergente]"*"abaixo da mínima"* ]]
  fake 99.0.0; setup_sh --only node; [ "$status" -eq 0 ]; [[ "$output" == *"99.0.0 (testada"* ]]
}
@test "o motivo não mostra a pasta pessoal, que tem o nome do usuário" {
  mkdir -p "$HOME/.local/bin"; printf '#!/bin/sh\n' > "$HOME/.local/bin/node"; chmod +x "$HOME/.local/bin/node"
  setup_sh --only node; [ "$status" -eq 2 ]
  [[ "$output" == *"[divergente]"*"~/.local/bin/node existe"* && "$output" != *"$HOME"* ]]
}
@test "download com SHA-256 errado não é instalado" {
  cat > "$T/bin/curl" <<'C'
#!/bin/bash
while (($#)); do [[ $1 == -o ]] && out=$2; url=$1; shift; done
case $out in *checksums.txt) echo "$(printf 0%.0s {1..64})  $(ls "$(dirname "$out")" | grep tar.gz)" > "$out" ;; *) echo falso > "$out" ;; esac
C
  chmod +x "$T/bin/curl"
  setup_sh --apply --only lazygit; [ "$status" -eq 1 ]; [[ "$output" == *"não confere"* ]]; [ ! -e "$HOME/.local/bin/lazygit" ]
}
@test "wsl.conf: preserva o resto do arquivo" {
  printf '# c\n[boot]\nsystemd=false\n\n[user]\ndefault=x\n' > "$T/w"
  run python3 "$ROOT/components/linux/lib/textconf.py" ini "$T/w" boot systemd true
  [ "$output" = "$(printf '# c\n[boot]\nsystemd=true\n\n[user]\ndefault=x')" ]
}
@test "perfil: recusa valores inválidos, campos desconhecidos e porta 11434 no secundário" {
  for bad in '.ollama.port="1"' '.senha="x"' '.workspace.areas[0].name="../x"' '.wsl.distro="a;b"' 'del(.git)' '.ollama.env.PATH="x"' \
             '.workspace.company="a$(id)"' '.linux.gpu=1' '.mode="secondary"' '.versions.node.tested="24;x"' '.workspace.areas=[]' '.ollama.models[0].name="a b:1"'; do
    cp "$ROOT/config/primary.example.json" "$P"; edit "$bad"; setup_sh --apply --only workspace
    [ "$status" -eq 1 ] || { echo "aceito: $bad"; false; }; [ ! -e "$HOME/projetos" ]
  done
  cp "$ROOT/config/secondary.example.json" "$P"; setup_sh --only codex-config; [ "$status" -eq 0 ]
}
@test "perfil: mesmos casos dos outros validadores" {
  total=$(jq length "$ROOT/tests/perfil-casos.json"); [ "$total" -gt 100 ]
  for ((i = 0; i < total; i++)); do
    case=$(jq -c ".[$i]" "$ROOT/tests/perfil-casos.json")
    jq --argjson c "$case" 'def path: split(".") | map(tonumber? // .); delpaths([$c.remove // [] | .[] | path])
      | reduce (($c.set // {}) | to_entries[]) as $e (.; setpath($e.key | path; $e.value))' "$ROOT/config/primary.example.json" > "$P"
    setup_sh --only codex-config
    [ "$status" -eq "$(jq 'if .valid then 0 else 1 end' <<< "$case")" ] || { echo "divergiu: $case: $output"; false; }
  done
}
@test "perfil: a seção wsl é opcional, porque o Linux nativo não a usa" {
  edit 'del(.wsl)'; setup_sh --only codex-config; [ "$status" -eq 0 ]
}
@test "opções inválidas são recusadas" {
  setup_sh --only naoexiste; [ "$status" -eq 1 ]; setup_sh --prune; [ "$status" -eq 1 ]; setup_sh --only; [ "$status" -eq 1 ]
}
@test "não existe docker system prune no projeto executável" { ! grep -rn 'system prune' "$ROOT/components" "$ROOT/setup.ps1"; }
