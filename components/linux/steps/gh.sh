# shellcheck shell=bash
# GitHub CLI, do repositório oficial. Depende de: packages. Administrador: sim.
check_gh() { check_tool gh gh; }
add_gh_repo() {
  apt_repo github-cli https://cli.github.com/packages/githubcli-archive-keyring.gpg /etc/apt/keyrings/githubcli-archive-keyring.gpg \
    "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main"
}
apply_gh() {
  change "adicionar o repositório oficial do GitHub CLI" add_gh_repo
  change "instalar gh $(get versions.gh.tested)" apt_install_tested gh gh
}
