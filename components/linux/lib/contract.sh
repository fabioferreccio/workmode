# shellcheck shell=bash
# O contrato de cada componente em steps/*.sh, e o que aparece na tela e no log:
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
