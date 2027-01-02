#!/usr/bin/env bash
# Confere o .deb e o instala, atualiza e remove em contêineres limpos das duas LTS, ao mesmo tempo. Uso: testar-deb.sh <arquivo .deb>
set -euo pipefail
deb=$(realpath "$1") version=$(cat "$(dirname "$0")/../VERSION")
out=$(mktemp -d); trap 'rm -rf "$out"' EXIT

on_lts() {
  docker run --rm -v "$deb:/pacote/workmode.deb:ro" -e VERSION="$version" "ubuntu:$1" bash -ec '
    fail() { echo "FALHOU: $1"; exit 1; }
    export DEBIAN_FRONTEND=noninteractive; apt-get update -qq
    quiet() { apt-get -y -qq --no-install-recommends "$@" > /tmp/apt 2>&1 || { cat /tmp/apt; fail "apt-get $*"; }; }
    # A imagem do contêiner pula /usr/share/doc; uma máquina de verdade, não
    rm -f /etc/dpkg/dpkg.cfg.d/excludes

    # Em um sistema limpo, antes de instalar qualquer ferramenta de teste: as dependências declaradas bastam
    quiet install /pacote/workmode.deb
    for program in workmode workmode-bandeja; do ! ldd "/usr/bin/$program" | grep "not found" || fail "biblioteca do $program"; done
    ldconfig -p | grep -q libayatana-appindicator3.so.1 || fail "biblioteca do ícone"
    # O curl é só recomendado: o apt o traz por padrão, e sem ele o resto funciona
    ! command -v curl > /dev/null || fail "o curl veio sem ser pedido"
    code=0; workmode check-update > /tmp/versao 2>&1 || code=$?
    [ "$code" = 1 ] && grep -q "^Versão instalada: $VERSION" /tmp/versao && grep -q "falta o curl" /tmp/versao || { cat /tmp/versao; fail "explicar a falta do curl"; }
    quiet purge workmode
    apt-get -s install /pacote/workmode.deb | grep -q "^Inst curl " || fail "o apt não instalaria o curl por padrão"

    # Daqui em diante, só o pacote muda: o que ele traz junto já está instalado
    quiet install xvfb xauth dbus x11-utils
    useradd -m pessoa; mkdir -p /home/pessoa/.config/dev.workmode.bandeja; echo meu > /home/pessoa/.config/dev.workmode.bandeja/perfil.json
    list() { find / -xdev \( -path /proc -o -path /sys -o -path /var -o -path /tmp -o -path /pacote \) -prune -o -print | sort; }
    list > /tmp/antes; cat /etc/passwd /etc/group > /tmp/contas
    clean() {
      list | diff /tmp/antes - || fail "$1: sobrou ou sumiu arquivo"
      cat /etc/passwd /etc/group | cmp - /tmp/contas || fail "$1: mudou conta ou grupo"
    }

    # Atualizar: o mesmo pacote com número menor e um arquivo que a versão nova não tem
    dpkg-deb -R /pacote/workmode.deb /tmp/velho
    sed -i "s/^Version: .*/Version: 0.0.1/" /tmp/velho/DEBIAN/control; touch /tmp/velho/usr/share/doc/workmode/velho
    dpkg-deb --root-owner-group -b /tmp/velho /tmp/velho.deb > /dev/null
    quiet install /tmp/velho.deb
    quiet install /pacote/workmode.deb
    [ "$(dpkg-query -W -f "\${Version}" workmode)" = "$VERSION" ] && [ ! -e /usr/share/doc/workmode/velho ] || fail atualizar
    quiet install --reinstall /pacote/workmode.deb
    dpkg --verify workmode | { ! grep .; } || fail "arquivo diferente do pacote"

    [ "$(workmode --version)" = "workmode $VERSION" ] || fail versao
    code=0; workmode status --profile /usr/share/doc/workmode/examples/primary.example.json > /tmp/status 2>&1 || code=$?
    if grep -qi microsoft /proc/sys/kernel/osrelease; then
      [ "$code" = 1 ] && grep -q "nada foi alterado" /tmp/status || fail "deveria recusar dentro do WSL"
    else
      # Sem um perfil salvo, a bandeja abriria antes a escolha do perfil
      echo "{\"profile\":\"/usr/share/doc/workmode/examples/primary.example.json\"}" > /tmp/bandeja.json
      [ "$code" = 0 ] && grep -q "^Desligado | Linux" /tmp/status || { cat /tmp/status; fail status; }
    fi
    zcat /usr/share/doc/workmode/LICENCAS-DE-TERCEIROS.txt.gz > /tmp/licencas
    grep -q "^tauri " /tmp/licencas || fail licencas
    # Sem quem mostre ícones, ou dentro do WSL, a bandeja abre uma janela com a explicação
    cp -r /home/pessoa /tmp/pessoa
    if [ -e /tmp/bandeja.json ]; then mv /tmp/bandeja.json /tmp/pessoa/.config/dev.workmode.bandeja/; fi
    chown -R pessoa /tmp/pessoa
    cat > /tmp/abrir <<"ABRIR"
      workmode-bandeja & tray=$!
      for _ in $(seq 40); do
        if xwininfo -root -tree | grep -q "\"Workmode\""; then kill "$tray"; exit 0; fi
        sleep 0.5
      done
      exit 1
ABRIR
    runuser -u pessoa -- env HOME=/tmp/pessoa XDG_RUNTIME_DIR=/tmp/pessoa timeout 60 \
      dbus-run-session -- xvfb-run -a bash /tmp/abrir > /tmp/bandeja 2>&1 || { cat /tmp/bandeja; fail "abrir a bandeja"; }

    # Sem perfil salvo, abre a janela de preparação. Dentro do WSL, a recusa usa o outro título
    if [ -e /tmp/pessoa/.config/dev.workmode.bandeja/bandeja.json ]; then
      rm /tmp/pessoa/.config/dev.workmode.bandeja/bandeja.json
      sed -i "s/\"Workmode/\"Preparar este computador/" /tmp/abrir
      runuser -u pessoa -- env HOME=/tmp/pessoa XDG_RUNTIME_DIR=/tmp/pessoa WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 timeout 60 \
        dbus-run-session -- xvfb-run -a bash /tmp/abrir > /tmp/bandeja 2>&1 || { cat /tmp/bandeja; fail "abrir a preparação"; }
    fi

    quiet remove workmode; clean remover
    quiet install /pacote/workmode.deb
    quiet purge workmode; clean purge'
  echo "deb no Ubuntu $1: OK"
}

inspect() {
  docker run --rm -v "$deb:/workmode.deb:ro" ubuntu:26.04 bash -ec '
    fail() { echo "FALHOU: $1"; exit 1; }
    [ "$(dpkg-deb --ctrl-tarfile /workmode.deb | tar -t | sort | xargs)" = "./ ./control ./md5sums" ] || fail "tem script de instalação"
    [[ "$(dpkg-deb -f /workmode.deb Maintainer)" == "Workmode <"*"@users.noreply.github.com>" ]] || fail "endereço do pacote"
    dpkg-deb -c /workmode.deb | awk "\$2 != \"root/root\" || \$1 !~ /^(drwxr-xr-x|-rw-r--r--|-rwxr-xr-x)\$/ { print; bad = 1 } END { exit bad }" \
      || fail "dono ou permissão"
    dpkg-deb -c /workmode.deb | awk "\$6 !~ /^\.\/(usr\/((bin|share)\/.*)?)?\$/ { print; bad = 1 } END { exit bad }" || fail "arquivo fora de /usr"
    apt-get update -qq; apt-get install -y -qq --no-install-recommends lintian desktop-file-utils > /dev/null 2>&1
    dpkg-deb -x /workmode.deb /tmp/x; desktop-file-validate /tmp/x/usr/share/applications/*.desktop
    useradd -m t; su t -c "lintian --fail-on error,warning --suppress-tags no-manual-page,initial-upload-closes-no-bugs /workmode.deb"'
  echo "metadados e lintian: OK"
}

on_lts 24.04 > "$out/1" 2>&1 & first=$!
on_lts 26.04 > "$out/2" 2>&1 & second=$!
inspect > "$out/3" 2>&1 & third=$!
code=0
for pid in $first $second $third; do wait "$pid" || code=1; done
cat "$out"/[123]
exit $code
