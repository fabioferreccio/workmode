#!/usr/bin/env bash
# Abre as páginas das janelas em um WebKit de verdade e segue o roteiro.js. Nada do computador é lido nem alterado.
# Uso: rodar.sh [pasta para uma foto de cada cena]
set -euo pipefail
cd "$(dirname "$0")/../.."
docker build -q -t workmode-tela-test tests/tela > /dev/null
photos=()
if [[ -n "${1:-}" ]]; then mkdir -p "$1"; photos=(-v "$(realpath "$1"):/fotos" -e FOTOS=/fotos -e "TEMA=${TEMA:-escuro}"); fi
docker run --rm --network none -v "$PWD:/repo:ro" "${photos[@]}" workmode-tela-test \
  dbus-run-session -- xvfb-run -a -s '-screen 0 1280x1024x24' python3 -B /repo/tests/tela/rodar.py
