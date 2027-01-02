# shellcheck shell=bash
# Codex CLI, pelo npm. Depende de: node. Administrador: não.
# "codex --version" cria arquivos em ~/.codex/tmp; para só ler, a versão vem do pacote do npm.
check_codex() {
  local bin dir
  bin=$(linux_cmd codex) || { check_version codex ''; return; }
  dir=$(dirname "$(dirname "$(realpath "$bin")")")
  if ! grep -qs '"name": *"@openai/codex"' "$dir/package.json"; then check_tool codex codex
  elif ! compgen -G "$dir/node_modules/@openai/codex-*/package.json" > /dev/null \
    && ! compgen -G "$dir/../codex-*/package.json" > /dev/null; then diverge "instalação incompleta: falta o pacote nativo"
  else check_version codex "$(grep -m1 '"version"' "$dir/package.json" | first_version)"; fi
}
apply_codex() {
  local v; v=$(get versions.codex.tested)
  change "instalar Codex CLI $v com npm" npm_install "@openai/codex@$v" codex
}
