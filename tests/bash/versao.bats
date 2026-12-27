#!/usr/bin/env bats
# Cada caso estraga uma cópia dos arquivos e exige que tests/versao.py reclame.

setup() {
  ROOT="$BATS_TEST_DIRNAME/../.."; R="$BATS_TEST_TMPDIR"
  cp "$ROOT"/{AGENTS.md,CONTRIBUTING.md} "$R"
  echo 0.2.0 > "$R/VERSION"
  printf '# Mudanças\n\n## [Unreleased]\n\n## [0.2.0] - 2026-02-01\n\n### Adicionado\n- b\n\n## [0.1.0] - 2026-01-01\n' > "$R/CHANGELOG.md"
}
versao() { run python3 -B "$ROOT/tests/versao.py" "$R"; }
recusa() { versao; echo "$output"; [ "$status" -eq 1 ]; [[ "$output" == *"$1"* ]]; }

@test "versão: arquivos coerentes são aceitos" { versao; [ "$status" -eq 0 ]; [[ "$output" == *"OK (0.2.0)"* ]]; }
@test "versão: VERSION diferente do CHANGELOG é recusada" { echo 0.3.0 > "$R/VERSION"; recusa "VERSION é 0.3.0"; }
@test "versão: número fora do SemVer é recusado" {
  for bad in 0.2 v0.2.0 0.02.0 "0.2.0 "; do echo "$bad" > "$R/VERSION"; recusa "não é MAJOR.MINOR.PATCH"; done
}
@test "versão: CHANGELOG sem [Unreleased] no topo é recusado" { sed -i '/Unreleased/d' "$R/CHANGELOG.md"; recusa "[Unreleased]"; }
@test "versão: ordem, data e grupo inválidos são recusados" {
  cp "$R/CHANGELOG.md" "$R/ok"
  sed -i 's/\[0.1.0\]/[0.2.1]/' "$R/CHANGELOG.md"; recusa "fora de ordem"
  sed 's/2026-02-01/2026-02-31/' "$R/ok" > "$R/CHANGELOG.md"; recusa "título inválido"
  sed 's/### Adicionado/### Novidades/' "$R/ok" > "$R/CHANGELOG.md"; recusa "grupo desconhecido"
}
@test "versão: matriz diferente entre AGENTS e CONTRIBUTING é recusada" { sed -i 's/| `fix` |/| `fixo` |/' "$R/AGENTS.md"; recusa "idêntica"; }
