#!/usr/bin/env bats
# Etapas do lançamento em uma cópia do projeto, com um "gh" falso que só anota os pedidos.

setup() {
  ROOT="$BATS_TEST_DIRNAME/../.."; R="$BATS_TEST_TMPDIR/r"; mkdir -p "$R/bin"; cd "$R" || exit 1
  cp -r "$ROOT"/{packaging,config,LICENSE} .
  echo 0.2.0 > VERSION
  printf '# Mudanças\n\n## [Unreleased]\n- futuro\n\n## [0.2.0] - 2026-02-01\n\n### Adicionado\n- novo\n\n## [0.1.0] - 2026-01-01\n- velho\n' > CHANGELOG.md
  export GIT_AUTHOR_NAME=a GIT_COMMITTER_NAME=a GIT_AUTHOR_EMAIL=a@example.com GIT_COMMITTER_EMAIL=a@example.com
  git init -q -b main . && git add VERSION && git commit -qm "chore: lançar versão 0.2.0"
  git update-ref refs/remotes/origin/main HEAD
}
lancar() { run python3 -B packaging/lancar.py "$@"; echo "$output"; }

@test "lançamento: notas são só a seção da versão" {
  lancar notas; [ "$status" -eq 0 ]; [ "$output" = "$(printf '### Adicionado\n- novo')" ]
}
@test "lançamento: tag certa é aceita; número, tipo ou lugar errado, não" {
  git tag -a v0.2.0 -m x; lancar conferir v0.2.0; [ "$status" -eq 0 ]
  git tag -a v0.3.0 -m x; lancar conferir v0.3.0; [ "$status" -eq 1 ]; [[ "$output" == *"não corresponde"* ]]
  git tag -d v0.2.0; git tag v0.2.0; lancar conferir v0.2.0; [ "$status" -eq 1 ]; [[ "$output" == *"não é anotada"* ]]
  git commit -q --allow-empty -m "fix: fora"; git tag -d v0.2.0; git tag -a v0.2.0 -m x
  lancar conferir v0.2.0; [ "$status" -eq 1 ]; [[ "$output" == *"não está na main"* ]]
}
@test "lançamento: versão sem notas é recusada" { echo 0.9.0 > VERSION; lancar conferir; [ "$status" -eq 1 ]; }
@test "lançamento: zip completo e sempre igual, com somas que conferem" {
  cp -r "$ROOT"/{setup.ps1,schema,components} .
  echo programa > workmode.exe; echo avisos > avisos.txt
  lancar zip workmode.exe avisos.txt a; touch workmode.exe; lancar zip workmode.exe avisos.txt b
  cmp a/*.zip b/*.zip
  run python3 -c 'import sys, zipfile; print(*zipfile.ZipFile(sys.argv[1]).namelist())' a/workmode-0.2.0-windows-x64.zip
  for name in workmode.exe LICENSE.txt LICENCAS-DE-TERCEIROS.txt config/primary.example.json \
    setup/setup.ps1 setup/schema/profile.schema.json setup/components/windows/lib/runner.ps1 setup/components/linux/files/rag-local; do [[ "$output" == *"workmode-0.2.0/$name"* ]]; done
  lancar somas a; (cd a && sha256sum -c SHA256SUMS)
  mkdir vazia; lancar somas vazia; [ "$status" -eq 1 ]
}
@test "lançamento: caminho de usuário no executável é recusado sem ser mostrado" {
  printf 'x\0/rustc/abc/lib.rs' > ok; lancar limpo ok; [ "$status" -eq 0 ]
  printf 'x\0C:\\Users\\fulano\\a.rs' > a; printf '/home/fulano/a.rs' > b; printf 'x C:\\Users\\fulano' | iconv -t UTF-16LE > c
  for file in a b c; do lancar limpo "$file"; [ "$status" -eq 1 ]; [[ "$output" != *fulano* ]]; done
}
@test "ícones: cada tamanho vira um PNG na pasta do tema, e outro formato é recusado" {
  lancar icones "$ROOT/app/icons/icon.ico" tema; [ "$status" -eq 0 ]
  [ "$(cd tema && find . -type f | sort -V | xargs)" = "$(printf './%s/apps/workmode.png ' 16x16 24x24 32x32 48x48 256x256 | xargs)" ]
  python3 - <<'PY'
import pathlib, struct
for file in pathlib.Path("tema").rglob("*.png"):
    assert "%dx%d" % struct.unpack(">II", file.read_bytes()[16:24]) == file.parts[1], file
PY
  python3 -c 'import struct; open("bmp.ico", "wb").write(struct.pack("<3H4B2H2I", 0, 1, 1, 16, 16, 0, 0, 1, 32, 4, 22) + b"BMP ")'
  lancar icones bmp.ico outro; [ "$status" -eq 1 ]; [[ "$output" == *"não é PNG"* ]]
}
rascunho() {
  printf '#!/bin/sh\necho "$@" >> pedidos\n[ "$1" = api ] || exit 0\n%s\n' "$1" > bin/gh; chmod +x bin/gh; : > pedidos
  mkdir -p saida; touch saida/a.zip notas
  PATH="$R/bin:$PATH" GH_REPO=a/b run packaging/rascunho.sh v0.2.0 notas saida; echo "$output"
}
@test "rascunho: cria se não existe, refaz se é rascunho e não toca no publicado" {
  rascunho "true"; [ "$status" -eq 0 ]; grep -q "^release create v0.2.0 --draft --verify-tag --title v0.2.0 --notes" pedidos
  rascunho "echo true"; [ "$status" -eq 0 ]; grep -q "^release edit v0.2.0 --draft --verify-tag --title v0.2.0 --notes" pedidos; grep -q "^release upload v0.2.0 --clobber saida/a.zip" pedidos; ! grep -q create pedidos
  rascunho "echo false"; [ "$status" -eq 1 ]; ! grep -q "^release" pedidos
  rascunho "echo erro de rede >&2; exit 1"; [ "$status" -ne 0 ]; ! grep -q "^release" pedidos
}
