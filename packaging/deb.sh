#!/usr/bin/env bash
# Gera o .deb só com a CLI. Rode na LTS mais antiga aceita: o programa pede a glibc de onde foi compilado, ou mais nova.
# Precisa do Rust e do dpkg-dev. Uso: deb.sh <pasta de saída>
set -euo pipefail
output=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
unset CARGO_TARGET_DIR
version=$(cat VERSION) target=x86_64-unknown-linux-gnu
maintainer="Workmode <fabioferreccio@users.noreply.github.com>"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
root=$work/raiz doc=$work/raiz/usr/share/doc/workmode

cargo build --locked --release --target "$target" -p workmode
install -Dm755 "target/$target/release/workmode" "$root/usr/bin/workmode"
strip "$root/usr/bin/workmode"
python3 packaging/lancar.py limpo "$root/usr/bin/workmode"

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
depends=$(cd "$work" && dpkg-shlibdeps -O raiz/usr/bin/workmode 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
# Sem scripts de instalação: o pacote não cria serviço, usuário nem grupo, e não toca na pasta de ninguém
cat > "$root/DEBIAN/control" <<CONTROL
Package: workmode
Version: $version
Architecture: amd64
Maintainer: $maintainer
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $depends, procps
Section: utils
Priority: optional
Homepage: https://github.com/fabioferreccio/workmode
Description: liga e desliga o ambiente de desenvolvimento e IA
 Comando para ligar, pausar e desligar o ambiente de trabalho e recuperar a
 memória da máquina.
CONTROL
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
chmod 644 "$root/DEBIAN"/*; find "$root" -type d -exec chmod 755 {} +
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-315532800} dpkg-deb --root-owner-group --build "$root" "$output/workmode_${version}_amd64.deb"
