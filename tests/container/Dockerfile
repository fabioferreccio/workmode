# Simula um Ubuntu recém-instalado no WSL2: usuário comum com sudo, python3 e curl.
FROM ubuntu:26.04
RUN apt-get update -qq && apt-get install -y -qq sudo curl ca-certificates python3 > /dev/null \
 && useradd -m -s /bin/bash dev && echo 'dev ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/dev
COPY --chown=dev:dev . /opt/setup
USER dev
ENV USER=dev
WORKDIR /home/dev
