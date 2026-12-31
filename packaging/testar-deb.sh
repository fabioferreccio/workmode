#!/usr/bin/env bash
# Instala, reinstala e remove o .deb em contêineres limpos das duas LTS. Uso: testar-deb.sh <arquivo .deb>
set -euo pipefail
deb=$(realpath "$1") version=$(cat "$(dirname "$0")/../VERSION")
for lts in 24.04 26.04; do
  docker run --rm -v "$deb:/pacote/workmode.deb:ro" -e VERSION="$version" "ubuntu:$lts" bash -ec '
    fail() { echo "FALHOU: $1"; exit 1; }
    export DEBIAN_FRONTEND=noninteractive; apt-get update -qq
    # A imagem do contêiner pula /usr/share/doc; uma máquina de verdade, não
    rm -f /etc/dpkg/dpkg.cfg.d/excludes
    mkdir -p /root/.config/workmode; echo meu > /root/.config/workmode/perfil.json
    list() { find / -xdev \( -path /proc -o -path /sys -o -path /var -o -path /tmp -o -path /pacote \) -prune -o -print | sort; }
    list > /tmp/antes; cat /etc/passwd /etc/group > /tmp/contas
    apt-get install -y -qq --no-install-recommends /pacote/workmode.deb > /tmp/apt 2>&1 || { cat /tmp/apt; fail instalar; }
    [ "$(workmode --version)" = "workmode $VERSION" ] || fail versao
    code=0; workmode status --profile /usr/share/doc/workmode/examples/primary.example.json > /tmp/status 2>&1 || code=$?
    if grep -qi microsoft /proc/sys/kernel/osrelease; then
      [ "$code" = 1 ] && grep -q "nada foi alterado" /tmp/status || fail "deveria recusar dentro do WSL"
    else
      [ "$code" = 0 ] && grep -q "^Desligado | Linux" /tmp/status || { cat /tmp/status; fail status; }
    fi
    zcat /usr/share/doc/workmode/LICENCAS-DE-TERCEIROS.txt.gz | grep -q crates.io || fail licencas
    apt-get install -y -qq --reinstall /pacote/workmode.deb > /dev/null 2>&1 || fail reinstalar
    cat /etc/passwd /etc/group | cmp - /tmp/contas || fail "criou conta ou grupo"
    apt-get purge -y -qq workmode > /dev/null 2>&1 || fail remover
    list | diff /tmp/antes - || fail "sobrou ou sumiu arquivo"'
  echo "deb no Ubuntu $lts: OK"
done
docker run --rm -v "$deb:/workmode.deb:ro" ubuntu:26.04 bash -ec '
  apt-get update -qq; apt-get install -y -qq --no-install-recommends lintian > /dev/null 2>&1
  useradd -m t; su t -c "lintian --fail-on error,warning --suppress-tags no-manual-page,initial-upload-closes-no-bugs /workmode.deb"'
echo "lintian: OK"
