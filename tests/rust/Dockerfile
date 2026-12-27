# Compila e testa core/ e cli/, inclusive o executável do Windows (sem rodá-lo).
FROM rust:1.99.1-slim-trixie
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends gcc-mingw-w64-x86-64 > /dev/null \
 && rustup component add rustfmt clippy && rustup target add x86_64-pc-windows-gnu
