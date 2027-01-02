# shellcheck shell=bash
# lazygit em ~/.local/bin. Depende de: packages. Administrador: não.
check_lazygit() {
  local bin v=''
  if bin=$(linux_cmd lazygit); then v=$("$bin" --version 2>/dev/null | grep -oP '(^|, )version=\K[0-9.]+'); fi
  if [[ -n $bin && -z $v ]]; then diverge "$bin existe, mas não informa a versão"; else check_version lazygit "$v"; fi
}
apply_lazygit() {
  local v arch=x86_64; v=$(get versions.lazygit.tested)
  if [[ $(uname -m) == aarch64 ]]; then arch=arm64; fi
  change "instalar lazygit $v em ~/.local/bin" install_release lazygit jesseduffield/lazygit "$v" "lazygit_${v}_linux_$arch.tar.gz"
}
