# shellcheck shell=bash
# Pacotes do Ubuntu que os outros componentes usam. Depende de: nada. Administrador: sim.
BASE_PACKAGES=(ca-certificates curl git jq openssh-client python3 unzip xz-utils)
absent_packages() {
  local p
  for p in "${BASE_PACKAGES[@]}"; do
    dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q '^install ok installed$' || printf '%s ' "$p"
  done
}
check_packages() {
  local absent; absent=$(absent_packages)
  if [[ -n $absent ]]; then missing "faltam: $absent"; else ok; fi
}
install_packages() { apt_update; apt_get install -y -qq "$@"; }
apply_packages() {
  local list; read -ra list <<< "$(absent_packages)"
  change "instalar com apt: ${list[*]}" install_packages "${list[@]}"
}
