# shellcheck shell=bash
# Pastas de ~/projetos, com AGENTS.md e CLAUDE.md. Depende de: nada. Administrador: não.
WORKSPACE="$HOME/projetos"
absent_dirs() { local a _; while IFS=$'\x1f' read -r a _; do [[ -d $WORKSPACE/$a ]] || echo "$a"; done < <(profile areas); }
check_workspace() {
  local absent; absent=$(absent_dirs | tr '\n' ' ')
  [[ -e $WORKSPACE/AGENTS.md ]] || absent+='AGENTS.md '
  [[ -e $WORKSPACE/CLAUDE.md ]] || absent+='CLAUDE.md '
  if [[ -n $absent ]]; then missing "faltam em ~/projetos: $absent"; else ok "arquivos existentes são sempre preservados"; fi
}
write_agents() { profile render "$ROOT/templates/AGENTS.md.tmpl" "$WORKSPACE" > "$WORKSPACE/AGENTS.md"; }
apply_workspace() {
  local area
  while read -r area <&3; do change "criar ~/projetos/$area" mkdir -p "$WORKSPACE/$area"; done 3< <(absent_dirs)
  if [[ ! -e $WORKSPACE/AGENTS.md ]]; then change "criar ~/projetos/AGENTS.md a partir do modelo" write_agents; fi
  if [[ ! -e $WORKSPACE/CLAUDE.md ]]; then change "criar o link ~/projetos/CLAUDE.md -> AGENTS.md" ln -s AGENTS.md "$WORKSPACE/CLAUDE.md"; fi
}
