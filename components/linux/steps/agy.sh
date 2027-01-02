# shellcheck shell=bash
# Antigravity CLI. Depende de: packages. Administrador: não.
# O instalador oficial só entrega a versão atual (e confere o SHA-512); não dá para fixar outra.
check_agy() { check_tool agy agy; }
install_agy() {
  new_tmp
  fetch https://antigravity.google/cli/install.sh "$TMP/install.sh"
  bash "$TMP/install.sh"
}
apply_agy() { change "instalar o Antigravity CLI (versão atual) com o instalador oficial" install_agy; }
