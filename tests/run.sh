#!/usr/bin/env bash
# Testes rápidos, em contêineres paralelos. O teste real de instalação é tests/container/run.sh.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
OUT=$(mktemp -d); trap 'rm -rf "$OUT"' EXIT
ubuntu() {
  docker run --rm -e LANG=C.UTF-8 -v "$PWD:/repo:ro" ubuntu:26.04 bash -c "apt-get update -qq && apt-get install -y -qq --no-install-recommends $1 > /dev/null 2>&1; cp -r /repo /tmp/repo; cd /tmp/repo; $2"
}
ubuntu shellcheck 'shellcheck -x -P . components/linux/setup.sh components/linux/lib/common.sh components/linux/steps/*.sh tests/run.sh tests/container/*.sh && echo "shellcheck: OK"' > "$OUT/1" 2>&1 & lint=$!
ubuntu 'bats jq git python3' 'python3 -B tests/docs.py && python3 -B tests/versao.py || exit 1; useradd -m t; chown -R t .; su t -c "LANG=C.UTF-8 bats tests/bash"' > "$OUT/2" 2>&1 & bash=$!
docker run --rm -v "$PWD:/repo:ro" mcr.microsoft.com/powershell:latest pwsh -NoProfile -Command '
  $ProgressPreference = "SilentlyContinue"; Install-Module Pester -RequiredVersion 5.7.1 -Force -SkipPublisherCheck -Scope CurrentUser
  Invoke-Pester /repo/tests/powershell -CI -Output Detailed' > "$OUT/3" 2>&1 & pester=$!
code=0
for pid in $lint $bash $pester; do wait "$pid" || code=1; done
cat "$OUT"/[123]
exit $code
