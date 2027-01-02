# shellcheck shell=bash
# Skills do perfil para os agentes. Depende de: node. Administrador: não.
absent_skills() { local n r v; while read -r n r v; do [[ -z $n || -d $HOME/.claude/plugins/marketplaces/$n ]] || echo "$n $r $v"; done < <(profile skills); }
check_skills() {
  local absent; absent=$(absent_skills | awk '{printf "%s ", $1}')
  if [[ -n $absent ]]; then missing "faltam: $absent"; else ok; fi
}
install_skill() {
  load_node; set -e
  linux_cmd npx > /dev/null || die "npx não encontrado; rode antes o componente node"
  npx --yes "github:$2#$3" plugin install "$1" --all-clients --force < /dev/null
}
apply_skills() {
  local name repo ref
  while read -r name repo ref <&3; do
    change "instalar $name de github.com/$repo ($ref)" install_skill "$name" "$repo" "$ref"
  done 3< <(absent_skills)
}
