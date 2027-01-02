# shellcheck shell=bash
# Node.js pelo nvm, na sua conta. Depende de: packages. Administrador: não.
check_node() { check_tool node node; }
install_nvm() {
  git -c advice.detachedHead=false clone -q --depth 1 --branch "v$1" https://github.com/nvm-sh/nvm.git "$HOME/.nvm"
}
install_node() {
  load_node
  set +u  # nvm não é compatível com -u; -b: só o binário pronto, sem compilar
  nvm install -b "$1" && nvm alias default "$1"
}
apply_node() {
  local version; version=$(get versions.node.tested)
  if [[ ! -s ${NVM_DIR:-$HOME/.nvm}/nvm.sh ]]; then
    change "instalar nvm $(get versions.nvm.tested) em ~/.nvm" install_nvm "$(get versions.nvm.tested)"
  fi
  change "instalar Node $version e usá-lo como padrão" install_node "$version"
}
