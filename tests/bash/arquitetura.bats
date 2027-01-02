#!/usr/bin/env bats
# Cada caso estraga uma cópia do código e exige que tests/arquitetura.py reclame.

setup() {
  ROOT="$BATS_TEST_DIRNAME/../.."; R="$BATS_TEST_TMPDIR"
  for crate in core platform cli app; do mkdir -p "$R/$crate"; cp "$ROOT/$crate/Cargo.toml" "$R/$crate"; cp -r "$ROOT/$crate/src" "$R/$crate"; done
}
confere() { run python3 -B "$ROOT/tests/arquitetura.py" "$R"; }
recusa() { confere; echo "$output"; [ "$status" -eq 1 ]; [[ "$output" == *"$1"* ]]; }
# No começo do arquivo: o que vem depois do módulo de testes não é conferido
no_codigo() { printf '%s\n' "$2" | cat - "$R/$1" > "$R/novo"; mv "$R/novo" "$R/$1"; }
depende() { sed -i "s|^\[dependencies\]|&\n$2|" "$R/$1/Cargo.toml"; }

@test "arquitetura: o código atual é aceito" { confere; echo "$output"; [ "$status" -eq 0 ]; }
@test "arquitetura: o núcleo não toca no sistema" {
  cp "$R/core/src/plan.rs" "$R/ok"
  for line in 'use std::fs;' 'use std::{fmt, process::Command};' 'fn x() { std::env::var("X"); }' 'use std::net::TcpStream;' 'fn x() { println!(""); }' 'use std::time::Instant;'; do
    cp "$R/ok" "$R/core/src/plan.rs"; no_codigo core/src/plan.rs "$line"; recusa "core/src/plan.rs: o núcleo não toca no sistema"
  done
}
@test "arquitetura: módulo em subpasta também é conferido" {
  mkdir "$R/core/src/novo"; echo 'use std::fs;' > "$R/core/src/novo/mod.rs"; recusa "core/src/novo/mod.rs"
}
@test "arquitetura: comentário, texto e teste não contam" {
  no_codigo core/src/plan.rs '// std::fs e unsafe'
  no_codigo core/src/plan.rs 'const X: &str = "std::fs e unsafe";'
  printf '#[cfg(test)]\nmod tests {\n    use std::fs;\n}\n' > "$R/core/src/outro.rs"
  confere; echo "$output"; [ "$status" -eq 0 ]
}
@test "arquitetura: dependência para cima é recusada" {
  depende core 'workmode-platform = { path = "../platform" }'; recusa "core não pode depender de platform"
  depende platform 'workmode = { path = "../cli" }'; recusa "platform não pode depender de cli"
  depende cli 'workmode-bandeja = { path = "../app" }'; recusa "cli não pode depender de app"
}
@test "arquitetura: biblioteca nova no núcleo é recusada" {
  depende core 'tokio = "1"'; recusa "dependência nova no núcleo: tokio"
}
@test "arquitetura: unsafe só nos dois arquivos do Windows" {
  no_codigo platform/src/linux.rs 'fn x() { unsafe { y() } }'; recusa "platform/src/linux.rs: unsafe fora"
}
