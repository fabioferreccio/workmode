#!/usr/bin/env bash
# Refaz app/icons a partir de docs/design/assets. Só ao mudar um desenho: o resultado fica no Git. Precisa do Docker. Uso: icones.sh
set -euo pipefail
cd "$(dirname "$0")/.."
docker run --rm -v "$PWD:/repo" -e DONO="$(id -u):$(id -g)" ubuntu:26.04 bash -ec '
  apt-get update -qq; apt-get install -y -qq --no-install-recommends librsvg2-bin python3 > /dev/null 2>&1
  cd /repo; fonte=docs/design/assets saida=app/icons tmp=$(mktemp -d); rm -rf "$saida/bandeja"; mkdir -p "$saida/bandeja"
  png() { rsvg-convert -w "$2" -h "$2" "$fonte/$1.svg" -o "$3"; }
  # O Windows reduz 32 para 16 sem borrar: o desenho segue a grade de 16. O GNOME usa 22, ou 44 em telas densas
  for estado in ligado pausado desligado erro; do png "tray-$estado" 44 "$saida/bandeja/$estado-44.png"; done
  for estado in ligado pausado desligado erro desligado-claro erro-claro; do png "tray-$estado" 32 "$saida/bandeja/$estado-32.png"; done
  for lado in 16 20; do png tray-ligado $lado "$tmp/$lado.png"; done
  for lado in 24 32; do png logo-pequena $lado "$tmp/$lado.png"; done
  for lado in 48 128 256; do png logo $lado "$tmp/$lado.png"; done
  cp "$tmp/128.png" "$saida/icon.png"
  python3 - "$tmp" "$saida/icon.ico" <<PY
import struct, sys
from pathlib import Path
images = [(side, Path(sys.argv[1], f"{side}.png").read_bytes()) for side in (16, 20, 24, 32, 48, 256)]
head, body, start = struct.pack("<3H", 0, 1, len(images)), b"", 6 + 16 * len(images)
for side, image in images:
    head += struct.pack("<4B2H2I", side % 256, side % 256, 0, 0, 1, 32, len(image), start + len(body))
    body += image
Path(sys.argv[2]).write_bytes(head + body)
PY
  chown -R "$DONO" "$saida"'
