# shellcheck shell=bash
# Bloco do ~/.bashrc: caminhos, nvm, porta do Ollama e pasta inicial. Depende de: nada. Administrador: não.
# Só entra no bloco o que ainda não existe no resto do ~/.bashrc.
outside_block() { sed '/^# >>> setup-dev-ia >>>$/,/^# <<< setup-dev-ia <<<$/d' "$HOME/.bashrc" 2>/dev/null | grep -v '^[[:space:]]*#' || true; }
current_block() { sed -n '/^# >>> setup-dev-ia >>>$/,/^# <<< setup-dev-ia <<<$/p' "$HOME/.bashrc" 2>/dev/null | sed '1d;$d'; }
# shellcheck disable=SC2016  # as variáveis são expandidas pelo ~/.bashrc
wanted_block() {
  local rest port; rest=$(outside_block); port=$(get ollama.port)
  grep -q '\.local/bin' <<< "$rest" || echo 'export PATH="$HOME/.local/bin:$PATH"'
  grep -q '\.maestri/bin' <<< "$rest" || echo 'export PATH="$HOME/.maestri/bin:$PATH"'
  if ! grep -q 'nvm\.sh' <<< "$rest"; then
    echo 'export NVM_DIR="$HOME/.nvm"'
    echo '[ ! -s "$NVM_DIR/nvm.sh" ] || . "$NVM_DIR/nvm.sh"'
  fi
  if [[ $port != 11434 ]]; then echo "export RAG_OLLAMA_PORT=$port"; fi
  if [[ $(get linux.startInWorkspace) == true ]] && ! grep -qE '^[[:space:]]*cd .*projetos' <<< "$rest"; then
    echo '[ "$PWD" != "$HOME" ] || [ ! -d "$HOME/projetos" ] || cd "$HOME/projetos"'
  fi
}
# Outro instalador (ex.: agy) pode acrescentar depois uma linha que o bloco já tem: repetida não é problema.
block_is_current() {
  local now line; now=$(current_block)
  while read -r line; do [[ -z $line ]] || grep -qxF -- "$line" <<< "$now" || return 1; done < <(wanted_block)
  [[ $(get ollama.port) != 11434 ]] || ! grep -q RAG_OLLAMA_PORT <<< "$now"
}
check_shell() {
  if block_is_current; then ok "~/.bashrc pronto"; else missing "bloco do ~/.bashrc desatualizado"; fi
}
write_bashrc() {
  new_tmp
  wanted_block > "$TMP/block"
  python3 -IB "$ROOT/lib/textconf.py" block "$HOME/.bashrc" "$TMP/block" > "$TMP/new"
  replace_file "$HOME/.bashrc" "$TMP/new"
}
apply_shell() {
  wanted_block | sed 's/^/      /'
  change "gravar essas linhas no bloco setup-dev-ia do ~/.bashrc" write_bashrc
}
