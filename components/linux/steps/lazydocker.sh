# shellcheck shell=bash
# lazydocker em ~/.local/bin. Depende de: packages. Administrador: não.
check_lazydocker() { check_tool lazydocker lazydocker; }
apply_lazydocker() {
  local v arch=x86_64; v=$(get versions.lazydocker.tested)
  if [[ $(uname -m) == aarch64 ]]; then arch=arm64; fi
  change "instalar lazydocker $v em ~/.local/bin" install_release lazydocker jesseduffield/lazydocker "$v" "lazydocker_${v}_Linux_$arch.tar.gz"
}
