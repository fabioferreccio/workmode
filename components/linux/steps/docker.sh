# shellcheck shell=bash
# Docker Engine oficial, com o Compose, e o seu usuário no grupo dele. Depende de: packages. Administrador: sim.
has_docker_ce() { dpkg-query -W -f='${Status}' docker-ce 2>/dev/null | grep -q '^install ok installed$'; }
check_docker() {
  if ! has_docker_ce; then
    if linux_cmd docker > /dev/null; then diverge "existe outro Docker (docker.io ou Docker Desktop)"; else check_version docker ''; fi
    return
  fi
  check_tool docker docker
  [[ $STATE == ok ]] || return 0
  if ! id -nG "$(id -un)" | grep -qw docker; then missing "falta incluir seu usuário no grupo docker"
  elif has_systemd && ! systemctl is-enabled --quiet docker; then missing "serviço docker desativado"; fi
}
add_docker_repo() {
  # shellcheck disable=SC1091
  . /etc/os-release
  apt_repo docker https://download.docker.com/linux/ubuntu/gpg /etc/apt/keyrings/docker.asc \
    "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu $VERSION_CODENAME stable"
}
install_docker() {
  apt_install_tested docker docker-ce docker-ce-cli
  apt_get install -y -qq containerd.io docker-buildx-plugin docker-compose-plugin
}
apply_docker() {
  if ! has_docker_ce && linux_cmd docker > /dev/null; then
    die "remova antes o outro Docker à mão; o setup não faz isso porque pode apagar contêineres"
  fi
  check_tool docker docker
  if ! has_docker_ce || [[ $STATE != ok ]]; then
    change "adicionar o repositório oficial do Docker" add_docker_repo
    change "instalar Docker Engine $(get versions.docker.tested)" install_docker
  fi
  change "incluir $(id -un) no grupo docker (equivale a acesso de root)" sudo usermod -aG docker "$(id -un)"
  if has_systemd; then change "ativar o serviço docker" sudo systemctl enable --now docker; fi
}
