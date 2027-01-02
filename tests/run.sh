#!/usr/bin/env bash
# Testes rápidos, em contêineres paralelos. O teste real de instalação é tests/container/run.sh.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
OUT=$(mktemp -d); trap 'rm -rf "$OUT"' EXIT
ubuntu() {
  docker run --rm -e LANG=C.UTF-8 -v "$PWD:/repo:ro" ubuntu:26.04 bash -c "apt-get update -qq && apt-get install -y -qq --no-install-recommends $1 > /dev/null 2>&1; cp -r /repo /tmp/repo; cd /tmp/repo; $2"
}
ubuntu shellcheck 'shellcheck -x -P . components/linux/setup.sh components/linux/lib/*.sh components/linux/steps/*.sh tests/run.sh tests/container/*.sh tests/fase-0/*.sh tests/tela/*.sh packaging/*.sh && echo "shellcheck: OK"' > "$OUT/1" 2>&1 & lint=$!
ubuntu 'bats jq git python3' 'python3 -B tests/docs.py && python3 -B tests/versao.py && python3 -B tests/arquitetura.py && python3 -B tests/componentes.py || exit 1; useradd -m t; chown -R t .; su t -c "LANG=C.UTF-8 bats tests/bash"' > "$OUT/2" 2>&1 & bash=$!
docker run --rm -v "$PWD:/repo:ro" mcr.microsoft.com/powershell:latest pwsh -NoProfile -Command '
  $ProgressPreference = "SilentlyContinue"; Install-Module Pester -RequiredVersion 5.7.1 -Force -SkipPublisherCheck -Scope CurrentUser
  Invoke-Pester /repo/tests/powershell -CI -Output Detailed' > "$OUT/3" 2>&1 & pester=$!
{ docker build -q -t workmode-rust-test -f tests/rust/Dockerfile . > /dev/null && docker run --rm -v "$PWD:/repo:ro" workmode-rust-test sh -ec '
  mkdir /tmp/repo; cd /repo; tar -c --exclude=./target --exclude=./.git . | tar -x -C /tmp/repo; cd /tmp/repo
  cargo fmt --check; cargo clippy -q --locked --all-targets -- -D warnings; cargo clippy -q --locked --target x86_64-pc-windows-gnu -- -D warnings; cargo test -q --locked
  cargo build -q --locked --release --target x86_64-pc-windows-gnu -p workmode
  ls "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/workmode.exe" > /dev/null; echo "rust: OK (testes e executável do Windows)"'; } > "$OUT/4" 2>&1 & rust=$!
docker run --rm -v "$PWD:/repo:ro" -w /repo rhysd/actionlint:1.7.12@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667 -color=false > "$OUT/5" 2>&1 \
  && echo "actionlint: OK" >> "$OUT/5" & actions=$!
tests/tela/rodar.sh > "$OUT/6" 2>&1 & screen=$!
code=0
for pid in $lint $bash $pester $rust $actions $screen; do wait "$pid" || code=1; done
cat "$OUT"/[123456]
exit $code
