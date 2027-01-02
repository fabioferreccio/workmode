# Compila e testa o Rust, inclusive os executáveis do Windows (sem rodá-los). Contexto: a raiz do projeto.
FROM rust:1.99.1-slim-trixie
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends gcc-mingw-w64-x86-64 \
      libwebkit2gtk-4.1-dev libayatana-appindicator3-dev > /dev/null \
 && rustup component add rustfmt clippy && rustup target add x86_64-pc-windows-gnu
# Só as dependências, com código vazio no lugar do nosso: esta camada é refeita apenas quando um Cargo.toml ou o Cargo.lock muda
WORKDIR /deps
COPY Cargo.toml Cargo.lock ./
COPY core/Cargo.toml core/
COPY platform/Cargo.toml platform/
COPY cli/Cargo.toml cli/
COPY app/Cargo.toml app/
ENV CARGO_TARGET_DIR=/deps/target CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_RETRY=10
RUN mkdir core/src platform/src cli/src app/src \
 && touch core/src/lib.rs platform/src/lib.rs cli/src/lib.rs app/src/lib.rs \
 && echo 'fn main() {}' | tee cli/src/main.rs app/src/main.rs > app/build.rs \
 && cargo fetch -q --locked
RUN cargo clippy -q --locked --all-targets && cargo test -q --locked --no-run
RUN cargo clippy -q --locked --target x86_64-pc-windows-gnu
RUN cargo build -q --locked --release --target x86_64-pc-windows-gnu -p workmode
# Tira o código vazio: o Cargo o confundiria com o nosso, que tem data mais antiga
RUN for target in "" "--target x86_64-pc-windows-gnu" "--release --target x86_64-pc-windows-gnu"; do \
      cargo clean -q --locked $target -p workmode-core -p workmode-platform -p workmode -p workmode-bandeja || exit 1; done
# Um teste lê repositórios de verdade. No fim, para não refazer as dependências
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends git > /dev/null
