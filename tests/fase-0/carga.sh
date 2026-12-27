#!/usr/bin/env bash
# Carga das provas da Fase 0, dentro da distro da VM. Chamado por provas.ps1.
set -euo pipefail
PG=workmode-f0-pg

sql() { docker exec "$PG" psql -h 127.0.0.1 -U postgres -qAtc "$1"; }
esperar() { # esperar <segundos> <comando...>
  local limite=$((SECONDS + $1)); shift
  until "$@" > /dev/null 2>&1; do
    ((SECONDS < limite)) || { echo "ERRO: tempo esgotado: $*" >&2; exit 1; }
    sleep 1
  done
}
ligar_banco() {
  esperar 120 docker info
  if docker container inspect "$PG" > /dev/null 2>&1; then docker start "$PG" > /dev/null
  else docker run -d --name "$PG" -e POSTGRES_HOST_AUTH_METHOD=trust postgres:17 > /dev/null; fi
  # Pelo endereço, e não pelo socket: na criação, o servidor provisório só atende pelo socket
  esperar 120 docker exec "$PG" pg_isready -h 127.0.0.1 -U postgres
}

case "${1:-}" in
  subir)
    ligar_banco
    sql 'create table if not exists prova (id bigserial primary key, texto text not null)'
    printf 'FROM alpine:3\nRUN head -c 209715200 /dev/urandom > /carga\n' | docker build -q --no-cache -t workmode-f0-build - > /dev/null
    echo 'carga: no ar' ;;
  gravar)
    docker exec -d "$PG" sh -c 'while psql -h 127.0.0.1 -U postgres -qc "insert into prova (texto) select md5(g::text) from generate_series(1, 100) g"; do :; done'
    sleep 5
    echo "linhas=$(sql 'select count(*) from prova')" ;;
  parar) docker stop -t 30 "$PG" > /dev/null; echo 'carga: parada' ;;
  conferir)
    desde=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    ligar_banco
    docker exec "$PG" pg_amcheck -h 127.0.0.1 -U postgres -d postgres --install-missing --heapallindexed
    echo "linhas=$(sql 'select count(*) from prova') integridade=ok recuperacao=$(docker logs --since "$desde" "$PG" 2>&1 | grep -c 'not properly shut down' || true)" ;;
  *) echo "Uso: $0 subir|gravar|parar|conferir" >&2; exit 1 ;;
esac
