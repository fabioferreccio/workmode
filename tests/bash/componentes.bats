#!/usr/bin/env bats
# Cada caso estraga uma cópia e exige que tests/componentes.py reclame.

setup() {
  ROOT="$BATS_TEST_DIRNAME/../.."; R="$BATS_TEST_TMPDIR"
  mkdir -p "$R/docs/referencia"; cp "$ROOT/setup.ps1" "$R"; cp -r "$ROOT/components" "$R"; cp "$ROOT/docs/referencia/perfil-e-componentes.md" "$R/docs/referencia"
  L="$R/components/linux"; W="$R/components/windows"
}
confere() { run python3 -B "$ROOT/tests/componentes.py" "$R"; }
recusa() { confere; echo "$output"; [ "$status" -eq 1 ]; [[ "$output" == *"$1"* ]]; }

@test "componentes: os atuais são aceitos" { confere; echo "$output"; [ "$status" -eq 0 ]; }
@test "componentes: arquivo fora da lista" {
  cp "$L/steps/gh.sh" "$L/steps/novo.sh"; cp "$W/user/vscode.ps1" "$W/user/outro.ps1"
  recusa "components/linux/steps/novo.sh: fora da lista"; recusa "components/windows/user/outro.ps1: fora da lista"
}
@test "componentes: nome na lista sem arquivo" { rm "$L/steps/gh.sh" "$W/machine/edge.ps1"; recusa "gh: está na lista"; recusa "edge: está na lista"; }
@test "componentes: referência incompleta ou com nome a mais" {
  sed -i 's/ `glab`/ `gitlab`/' "$R/docs/referencia/perfil-e-componentes.md"; recusa "glab.sh: fora de docs"; recusa "gitlab não existe"
}
@test "componentes: sem cabeçalho" { sed -i 2d "$L/steps/gh.sh"; sed -i 1d "$W/user/vscode.ps1"; recusa "gh.sh: falta o cabeçalho"; recusa "vscode.ps1: falta o cabeçalho"; }
@test "componentes: dependência que roda depois ou não existe" {
  sed -i '2s/Depende de: [a-z]*/Depende de: skills/' "$L/steps/gh.sh"; recusa "gh.sh: depende do que não roda antes: skills"
}
@test "componentes: a consulta não pode alterar" {
  sed -i 's/^check_gh() {/& change "x" true;/' "$L/steps/gh.sh"; sed -i "s/^    Get-VersionState 'vscode'/    Invoke-Change 'x' { }\n&/" "$W/user/vscode.ps1"
  recusa "gh.sh: a consulta altera"; recusa "vscode.ps1: a consulta altera"
}
@test "componentes: aplicar fora da porta única" {
  sed -i '/^apply_gh/,/^}/s/change "[^"]*"//' "$L/steps/gh.sh"; sed -i 's/Invoke-Change "[^"]*"/\&/' "$W/user/vscode.ps1"
  recusa "gh.sh: altera fora da porta única"; recusa "vscode.ps1: altera fora da porta única"
}
