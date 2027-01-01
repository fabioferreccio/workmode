# shellcheck shell=bash
# Funções comuns. Contrato de cada componente em steps/*.sh:
#   check_<nome>  define o estado com ok | missing | diverge. Nunca altera nada.
#   apply_<nome>  altera o sistema somente através de `change`.

STATE_DIR="$HOME/.local/state/setup-dev-ia"
RUN_ID="$(date +%Y%m%d-%H%M%S)-$$"
LOG_FILE="$STATE_DIR/logs/$RUN_ID.log"
STATE='' DETAIL=''

ok()      { STATE=ok DETAIL="${1:-}"; }
# O motivo também vai para o log do Windows: a pasta pessoal, que tem o nome do usuário, vira ~
without_home() { local home='~'; printf '%s' "${1//"$HOME"/$home}"; }
missing() { STATE=ausente DETAIL=$(without_home "${1:-}"); }
diverge() { STATE=divergente DETAIL=$(without_home "${1:-}"); }

# Só o texto escrito aqui vai para o log; a saída dos instaladores fica apenas na tela.
say() {
  printf '%s\n' "$*"
  if [[ $MODE == apply ]]; then printf '%s %s\n' "$(date +%T)" "$*" >> "$LOG_FILE"; fi
}
die() { say "    ERRO: $*" >&2; exit 1; }

# Única porta de saída para alterações: na simulação, só descreve.
change() {
  local text=$1; shift
  if [[ $MODE != apply ]]; then say "    [simulação] $text"; return 0; fi
  say "    -> $text"
  "$@"
}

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

backup() {
  [[ -e $1 ]] || return 0
  local dest="$STATE_DIR/backups/$RUN_ID$1"
  mkdir -p "$(dirname "$dest")"
  [[ -e $dest ]] || cp -pL "$1" "$dest"
}
# replace_file <destino> <arquivo novo>: backup e troca, mantendo permissões e links
replace_file() {
  backup "$1"
  mkdir -p "$(dirname "$1")"
  cat "$2" > "$1"
}
replace_root_file() { backup "$1"; sudo install -D -m 644 "$2" "$1"; }

has_systemd() { [[ -d /run/systemd/system ]]; }
new_tmp() { TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT; }
fetch() { curl -fsSL --proto '=https' --retry 3 --retry-all-errors --max-time 600 -o "$2" "$1"; }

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
