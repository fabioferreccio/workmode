#!/usr/bin/env bats

setup() {
  ROOT="$BATS_TEST_DIRNAME/../.."; R="$BATS_TEST_TMPDIR"; mkdir -p "$R/core/src"
  touch "$R/core/src/plan.rs"; printf '[núcleo](core/AGENTS.md) e `core/src/plan.rs`\n' > "$R/AGENTS.md"; printf '`src/plan.rs`, `core/` e `tipo/nome`\n' > "$R/core/AGENTS.md"
}
confere() { run python3 -B "$ROOT/tests/docs.py" "$R"; echo "$output"; }

@test "documentação: links e caminhos certos são aceitos" { confere; [ "$status" -eq 0 ]; [[ "$output" == *"1 links, 3 caminhos"* ]]; }
@test "documentação: link quebrado e caminho que não existe são recusados" {
  echo '[x](nada.md) `src/outro.rs`' >> "$R/core/AGENTS.md"; confere
  [ "$status" -eq 1 ]; [[ "$output" == *"core/AGENTS.md: link quebrado: nada.md"* ]]; [[ "$output" == *"core/AGENTS.md: caminho que não existe: src/outro.rs"* ]]
}
