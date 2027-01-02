# shellcheck shell=bash
# Instalar: apt, lançamentos do GitHub e npm. Chame só através de `change`.

has_systemd() { [[ -d /run/systemd/system ]]; }

apt_get() { sudo env DEBIAN_FRONTEND=noninteractive apt-get "$@"; }
apt_update() { apt_get update -qq; }

# apt_repo <nome> <url da chave> <arquivo da chave> <linha do repositório>
apt_repo() {
  new_tmp
  fetch "$2" "$TMP/key"
  sudo install -D -m 644 "$TMP/key" "$3"
  printf '%s\n' "$4" > "$TMP/list"
  sudo install -D -m 644 "$TMP/list" "/etc/apt/sources.list.d/$1.list"
  apt_update
}
# Versão completa do apt que corresponde à testada; se o repositório não a tiver, a atual.
apt_version() {
  local found
  found=$(apt-cache madison "$1" | awk '{print $3}' | awk -v v="$2" '{x=$0; sub(/^[0-9]+:/,"",x); if (x==v || index(x, v "-")==1 || index(x, v "~")==1) {print; exit}}')
  if [[ -z $found ]]; then
    found=$(apt-cache policy "$1" | awk '/Candidate:/{print $2}')
    say "    Aviso: $1 $2 não está no repositório; usando $found" >&2
  fi
  [[ -n $found && $found != '(none)' ]] || die "pacote $1 não encontrado"
  printf '%s\n' "$found"
}
# apt_install_tested <chave no perfil> <pacote>...
apt_install_tested() {
  local tested pkg v args=(); tested=$(get "versions.$1.tested"); shift
  for pkg in "$@"; do v=$(apt_version "$pkg" "$tested"); args+=("$pkg=$v"); done
  apt_get install -y -qq "${args[@]}"
}

# install_release <programa> <repositório> <versão> <arquivo>: baixa do GitHub e confere o SHA-256
install_release() {
  local base="https://github.com/$2/releases/download/v$3"
  new_tmp
  fetch "$base/$4" "$TMP/$4"
  fetch "$base/checksums.txt" "$TMP/checksums.txt"
  (cd "$TMP" && awk -v f="$4" '$2==f || $2=="*" f' checksums.txt | grep . | sha256sum -c --quiet -) || die "SHA-256 de $4 não confere"
  tar -xzf "$TMP/$4" -C "$TMP" "$1"
  install -D -m 755 "$TMP/$1" "$HOME/.local/bin/$1"
}

load_node() {
  export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
  # nvm.sh não é compatível com -e e -u
  # shellcheck disable=SC1091
  if [[ -s $NVM_DIR/nvm.sh ]]; then set +eu; . "$NVM_DIR/nvm.sh"; set -u; fi
}
# npm_install <pacote@versão> <programa>
# O npm ignora em silêncio a falha do pacote nativo (opcional); por isso, confere se o programa abre.
npm_install() {
  local try bin
  load_node
  linux_cmd npm > /dev/null || die "npm não encontrado; rode antes o componente node"
  for try in 1 2 3; do
    if npm install -g --force --no-fund --no-audit --loglevel error "$1"; then
      hash -r
      if bin=$(linux_cmd "$2") && [[ -n $(timeout 30 "$bin" --version 2>/dev/null | first_version) ]]; then return 0; fi
    fi
    say "    Tentativa $try de 3: a instalação de $2 ficou incompleta"
  done
  die "não foi possível instalar $1; confira a internet e o espaço em disco"
}
