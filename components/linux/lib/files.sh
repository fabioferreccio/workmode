# shellcheck shell=bash
# Arquivos: cópia de segurança, troca, pasta temporária e download. Chame só através de `change`.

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

new_tmp() { TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT; }
fetch() { curl -fsSL --proto '=https' --retry 3 --retry-all-errors --max-time 600 -o "$2" "$1"; }
