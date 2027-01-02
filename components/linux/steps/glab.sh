# shellcheck shell=bash
# GitLab CLI, do repositório do Ubuntu. Depende de: nada. Administrador: sim.
check_glab() { check_tool glab glab; }
install_glab() { apt_update; apt_install_tested glab glab; }
apply_glab() { change "instalar glab $(get versions.glab.tested) com apt" install_glab; }
