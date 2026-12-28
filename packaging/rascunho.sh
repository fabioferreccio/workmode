#!/usr/bin/env bash
# Cria ou refaz o rascunho do Release. Um Release publicado nunca é tocado. Uso: rascunho.sh <tag> <notas> <pasta>
set -euo pipefail
tag=$1 notes=$2 folder=$3
# Lista em vez de consultar um só: assim, erro de rede não se confunde com "não existe"
found=$(gh api --paginate "repos/$GH_REPO/releases" --jq ".[] | select(.tag_name == \"$tag\") | .draft")
case "$found" in
  "") gh release create "$tag" --draft --verify-tag --title "Workmode $tag" --notes-file "$notes" "$folder"/* ;;
  true)
    gh release edit "$tag" --draft --verify-tag --title "Workmode $tag" --notes-file "$notes"
    gh release upload "$tag" --clobber "$folder"/* ;;
  *) echo "o Release $tag já foi publicado ou está repetido; nada foi alterado" >&2; exit 1 ;;
esac
echo "rascunho $tag pronto: baixe, confira e publique pela página do Release"
