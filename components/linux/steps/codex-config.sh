# shellcheck shell=bash
# Sandbox do Codex, como o perfil pede. Depende de: nada. Administrador: não.
CODEX_CONFIG="$HOME/.codex/config.toml"
codex_sandbox() { awk '/^[ \t]*\[/{exit} /^[ \t]*sandbox_mode[ \t]*=/{gsub(/.*=[ \t]*"|".*/,""); print; exit}' "$CODEX_CONFIG" 2>/dev/null; }
check_codex_config() {
  local now; now=$(codex_sandbox)
  if [[ $(get linux.codexDangerFullAccess) != true ]]; then
    if [[ $now == danger-full-access ]]; then ok "atenção: o Codex já está sem sandbox, por configuração sua"; else ok "sandbox padrão mantido"; fi
  elif [[ $now == danger-full-access ]]; then ok "sem sandbox, como pede o perfil"
  elif [[ -z $now ]]; then missing "o perfil pede o Codex sem sandbox"
  else diverge "sandbox_mode atual: $now"; fi
}
write_codex_config() {
  new_tmp
  python3 -IB "$ROOT/lib/textconf.py" ini "$CODEX_CONFIG" '' sandbox_mode '"danger-full-access"' > "$TMP/new"
  replace_file "$CODEX_CONFIG" "$TMP/new"
}
apply_codex_config() { change "remover o sandbox do Codex em ~/.codex/config.toml" write_codex_config; }
