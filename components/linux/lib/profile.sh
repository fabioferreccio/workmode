# shellcheck shell=bash
# O perfil e as versões que ele pede.

profile() { python3 -IB "$ROOT/lib/profile.py" "$PROFILE_FILE" "$@"; }
get() { profile get "$1"; }

# Programa do Linux; ignora os do Windows que aparecem em /mnt.
linux_cmd() {
  local path
  while read -r path; do
    case $path in /mnt/*) ;; *) printf '%s\n' "$path"; return 0 ;; esac
  done < <(type -aP "$1")
  return 1
}

ver_ge() { [[ $(printf '%s\n%s\n' "$1" "$2" | sort -V | head -1) == "$2" ]]; }
first_version() { grep -oE '[0-9]+\.[0-9]+(\.[0-9]+)?' | head -1; }

# check_version <chave no perfil> <versão instalada>
check_version() {
  local tested min
  tested=$(get "versions.$1.tested"); min=$(get "versions.$1.min")
  if [[ -z $2 ]]; then missing "será instalada a $tested"
  elif ! ver_ge "$2" "$min"; then diverge "versão $2, abaixo da mínima $min (testada: $tested)"
  elif [[ $2 != "$tested" ]]; then ok "versão $2 (testada: $tested)"
  else ok "versão $2"; fi
}
# check_tool <chave> <programa> [argumento da versão]
check_tool() {
  local bin version=''
  if bin=$(linux_cmd "$2"); then
    version=$(timeout 20 "$bin" "${3:---version}" 2>/dev/null | first_version) || true
    [[ -n $version ]] || { diverge "$bin existe, mas não informa a versão"; return; }
  fi
  check_version "$1" "$version"
}
