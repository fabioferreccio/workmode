#!/usr/bin/env bash
# Setup do ambiente dentro do WSL2. Normalmente é chamado pelo setup.ps1.
set -uo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
COMPONENTS=(packages wsl-conf docker nvidia node shell claude codex codex-config agy gh glab lazygit lazydocker git ssh workspace rag-local skills ollama-link)

usage() {
  cat <<TXT
Uso: setup.sh --profile <arquivo.json> [--verify | --dry-run | --apply] [opções]
  --verify            só mostra o estado (padrão)
  --dry-run           mostra o que mudaria, sem alterar nada
  --apply             aplica o que falta
  --only a,b          só estes componentes
  --overwrite a,b     autoriza trocar configurações divergentes nestes componentes
  --list              lista os componentes
Saída: 0 tudo certo | 1 erro | 2 há pendências
TXT
}

MODE=verify PROFILE_FILE='' ONLY='' OVERWRITE=''
while (($#)); do
  case $1 in
    --verify) MODE=verify ;; --dry-run) MODE=dry-run ;; --apply) MODE=apply ;;
    --profile|--only|--overwrite)
      [[ $# -ge 2 ]] || { echo "Falta o valor de $1" >&2; exit 1; }
      case $1 in --profile) PROFILE_FILE=$2 ;; --only) ONLY=$2 ;; *) OVERWRITE=$2 ;; esac; shift ;;
    --list) printf '%s\n' "${COMPONENTS[@]}"; exit 0 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Opção desconhecida: $1" >&2; usage >&2; exit 1 ;;
  esac
  shift
done

in_list() { [[ ",$2," == *",$1,"* ]]; }
for name in ${ONLY//,/ } ${OVERWRITE//,/ }; do
  [[ " ${COMPONENTS[*]} " == *" $name "* ]] || { echo "Componente desconhecido: $name" >&2; exit 1; }
done
[[ $EUID -ne 0 ]] || { echo "Rode com o seu usuário do Linux, não como root." >&2; exit 1; }
command -v python3 > /dev/null || { echo "Falta o python3: sudo apt install -y python3" >&2; exit 1; }
[[ -f $PROFILE_FILE ]] || { echo "Perfil não encontrado: '$PROFILE_FILE'" >&2; exit 1; }
PROFILE_FILE=$(realpath "$PROFILE_FILE")

# shellcheck source=components/linux/lib/contract.sh
. "$ROOT/lib/contract.sh"
# shellcheck source=components/linux/lib/profile.sh
. "$ROOT/lib/profile.sh"
# shellcheck source=components/linux/lib/files.sh
. "$ROOT/lib/files.sh"
# shellcheck source=components/linux/lib/install.sh
. "$ROOT/lib/install.sh"
if ! errors=$(profile check); then printf 'Perfil inválido:\n%s\n' "$errors" >&2; exit 1; fi
for name in "${COMPONENTS[@]}"; do
  # shellcheck disable=SC1090
  . "$ROOT/steps/$name.sh"
done
export PATH="$HOME/.local/bin:$PATH"
umask 022
if [[ $MODE == apply ]]; then
  install -d -m 700 "$STATE_DIR" "$STATE_DIR/logs" "$STATE_DIR/backups"
  (umask 077; : > "$LOG_FILE")
fi

confirm() {
  in_list "$1" "$OVERWRITE" && return 0
  [[ $MODE == apply && -t 0 ]] || return 1
  local answer; read -rp "    Trocar a configuração atual (com backup)? [s/N] " answer
  [[ $answer == [sS] ]]
}

changed=0 pending=0 failed=0
load_node
say "WSL | perfil $(get mode) | modo $MODE"
for name in "${COMPONENTS[@]}"; do
  [[ -z $ONLY ]] || in_list "$name" "$ONLY" || continue
  fn=${name//-/_}
  "check_$fn"
  say "$(printf '%-11s %-13s %s' "[$STATE]" "$name" "$DETAIL")"
  [[ $STATE != ok ]] || continue
  if [[ $MODE == verify ]]; then pending=$((pending + 1)); continue; fi
  if [[ $STATE == divergente ]] && ! confirm "$name"; then
    say "    Mantido como está. Para trocar: --overwrite $name"
    pending=$((pending + 1)); continue
  fi
  # Subshell com -e: qualquer comando que falhe interrompe só este componente
  (set -e; "apply_$fn"); code=$?
  if [[ $MODE == dry-run ]]; then pending=$((pending + 1)); continue; fi
  if ((code)); then say "    Falhou (código $code)"; failed=$((failed + 1)); continue; fi
  hash -r; load_node
  "check_$fn"
  if [[ $STATE == ok ]]; then say "    Conferido: $DETAIL"; changed=$((changed + 1))
  else say "    Pendente: $DETAIL"; pending=$((pending + 1)); fi
done

say "Resumo: $changed alterado(s), $pending pendente(s), $failed com erro"
[[ $MODE != apply ]] || say "Log: $LOG_FILE"
((failed == 0)) || exit 1
((pending == 0)) || exit 2
