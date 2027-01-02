#!/usr/bin/env bash
# Gera o .deb com a CLI e a bandeja. Rode na LTS mais antiga aceita: o programa pede a glibc de onde foi compilado, ou mais nova.
# Precisa do Rust, do Python e destes pacotes: dpkg-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev. Uso: deb.sh <pasta de saída>
set -euo pipefail
output=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
unset CARGO_TARGET_DIR
version=$(cat VERSION) target=x86_64-unknown-linux-gnu
maintainer="Workmode <fabioferreccio@users.noreply.github.com>"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
root=$work/raiz doc=$work/raiz/usr/share/doc/workmode
programs=("$root/usr/bin/workmode" "$root/usr/bin/workmode-bandeja")

cargo build --locked --release --target "$target" -p workmode
cargo build --locked --release --target "$target" -p workmode-bandeja --features tauri/custom-protocol
for program in "${programs[@]}"; do install -Dm755 "target/$target/release/${program##*/}" "$program"; done
strip "${programs[@]}"
python3 packaging/lancar.py limpo "${programs[@]}"

install -Dm644 -t "$root/usr/share/applications" app/instalador/workmode-bandeja.desktop
python3 packaging/lancar.py icones app/icons/icon.ico "$root/usr/share/icons/hicolor"

install -Dm644 -t "$doc/examples" config/*.example.json
python3 packaging/lancar.py licencas "$target" | gzip -9n > "$doc/LICENCAS-DE-TERCEIROS.txt.gz"
gzip -9nc CHANGELOG.md > "$doc/CHANGELOG.md.gz"
day=$(sed -n "s/^## \[${version//./\\.}\] - //p" CHANGELOG.md)
printf 'workmode (%s) unstable; urgency=medium\n\n  * Mudanças em CHANGELOG.md.gz.\n\n -- %s  %s\n' \
  "$version" "$maintainer" "$(LC_ALL=C date -uRd "$day")" | gzip -9n > "$doc/changelog.gz"
{ printf 'Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n\nFiles: *\nCopyright: %s\nLicense: Expat\n' \
    "$(sed -n 's/^Copyright (c) //p' LICENSE)"
  sed '1,/^Copyright/d; /./,$!d; s/^$/./; s/^/ /' LICENSE; } > "$doc/copyright"
chmod 644 "$doc"/*.gz "$doc/copyright"

mkdir -p "$root/DEBIAN" "$work/debian"; touch "$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O raiz/usr/bin/* 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
# A biblioteca do ícone é aberta só durante o uso, então o dpkg-shlibdeps não a vê
depends+=", libayatana-appindicator3-1, procps"
# Sem scripts de instalação: o pacote não cria serviço, usuário nem grupo, e não toca na pasta de ninguém
cat > "$root/DEBIAN/control" <<CONTROL
Package: workmode
Version: $version
Architecture: amd64
Maintainer: $maintainer
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $depends
Recommends: curl
Section: utils
Priority: optional
Homepage: https://github.com/fabioferreccio/workmode
Description: liga e desliga o ambiente de desenvolvimento e IA
 Ícone na bandeja do sistema e comando para ligar, pausar e desligar o ambiente
 de trabalho e recuperar a memória da máquina.
 .
 Usa o Docker e o Ollama que já existem: não os instala nem os configura.
CONTROL
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
find "$root" -type f ! -path "*/bin/*" -exec chmod 644 {} +; find "$root" -type d -exec chmod 755 {} +
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-315532800} dpkg-deb --root-owner-group --build "$root" "$output/workmode_${version}_amd64.deb"
