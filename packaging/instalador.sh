#!/usr/bin/env bash
# Gera o instalador do Windows. Precisa do cargo-tauri; fora do Windows, também do NSIS. Uso: instalador.sh <alvo do Rust> <pasta de saída>
set -euo pipefail
target=$1 output=$(mkdir -p "$2" && cd "$2" && pwd)
cd "$(dirname "$0")/.."
python=$(command -v python3 || command -v python)
version=$(tr -d '\r' < VERSION)
unset CARGO_TARGET_DIR
parts=target/instalador release=target/$target/release
mkdir -p "$parts"
cargo build --locked --release --target "$target" -p workmode
cp "$release/workmode.exe" "$parts/"
"$python" packaging/lancar.py licencas "$target" > "$parts/LICENCAS-DE-TERCEIROS.txt"
(cd app && cargo tauri build --ci --target "$target" --bundles nsis --config instalador/tauri.json \
  --config "{\"version\": \"$version\"}" -- --locked)
"$python" packaging/lancar.py limpo "$release/workmode.exe" "$release/workmode-bandeja.exe"
cp "$release/bundle/nsis/Workmode_${version}_x64-setup.exe" "$output/workmode-$version-windows-x64-setup.exe"
