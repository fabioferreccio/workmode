#!/usr/bin/env bash
# Prova real em Ubuntu descartável: (1) --dry-run e --verify não mudam nenhum arquivo; (2) idempotência.
set -euo pipefail
cd "$(dirname "$0")/../.."
IMAGE=setup-dev-ia-test NAME=setup-dev-ia-dry-$$
cleanup() { docker rm -f "$NAME" > /dev/null 2>&1 || true; docker image rm -f "$IMAGE" > /dev/null 2>&1 || true; }
trap cleanup EXIT
docker build -q -t "$IMAGE" -f tests/container/Dockerfile . > /dev/null
echo "=== simulação em sistema vazio"
docker run --name "$NAME" "$IMAGE" bash -c 'for m in --verify --dry-run; do /opt/setup/components/linux/setup.sh --profile /opt/setup/config/primary.example.json $m; [ $? -eq 2 ] || exit 1; done'
diff=$(docker diff "$NAME")
[[ -z $diff ]] || { echo "A simulação alterou arquivos:"; echo "$diff"; exit 1; }
echo "SIMULAÇÃO: 0 arquivos alterados (docker diff vazio)"
docker run --rm "$IMAGE" bash /opt/setup/tests/container/inside.sh
