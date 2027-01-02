# shellcheck shell=bash
# GPU NVIDIA dentro dos contêineres, se o perfil pedir. Depende de: docker. Administrador: sim.
has_nvidia_runtime() { jq -e '.runtimes.nvidia' /etc/docker/daemon.json > /dev/null 2>&1; }
check_nvidia() {
  if [[ $(get linux.gpu) != true ]]; then ok "desligado no perfil"; return; fi
  check_tool nvidiaToolkit nvidia-ctk
  if [[ $STATE == ok ]] && ! has_nvidia_runtime; then missing "falta registrar a GPU no Docker"; fi
}
add_nvidia_repo() {
  # shellcheck disable=SC2016  # $(ARCH) é do apt, não do shell
  apt_repo nvidia-container-toolkit https://nvidia.github.io/libnvidia-container/gpgkey /etc/apt/keyrings/nvidia-container-toolkit.asc \
    'deb [signed-by=/etc/apt/keyrings/nvidia-container-toolkit.asc] https://nvidia.github.io/libnvidia-container/stable/deb/$(ARCH) /'
}
register_nvidia() { backup /etc/docker/daemon.json; sudo nvidia-ctk runtime configure --runtime=docker; }
apply_nvidia() {
  if has_systemd && [[ -n $(sudo -n docker ps -q 2>/dev/null || docker ps -q 2>/dev/null) ]]; then
    die "há contêineres em execução e o Docker precisa reiniciar; pare-os e rode de novo"
  fi
  check_tool nvidiaToolkit nvidia-ctk
  if [[ $STATE != ok ]]; then
    change "adicionar o repositório da NVIDIA" add_nvidia_repo
    change "instalar nvidia-container-toolkit $(get versions.nvidiaToolkit.tested)" \
      apt_install_tested nvidiaToolkit nvidia-container-toolkit nvidia-container-toolkit-base libnvidia-container-tools libnvidia-container1
  fi
  change "registrar a GPU em /etc/docker/daemon.json" register_nvidia
  if has_systemd; then change "reiniciar o serviço docker" sudo systemctl restart docker; fi
}
