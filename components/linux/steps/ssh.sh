# shellcheck shell=bash
# Chave SSH, se o perfil pedir e não houver nenhuma. Depende de: packages. Administrador: não.
check_ssh() {
  if [[ $(get linux.generateSshKey) != true ]]; then ok "desligado no perfil"
  elif [[ -f $HOME/.ssh/id_ed25519 ]]; then ok "chave existente"
  elif compgen -G "$HOME/.ssh/*.pub" > /dev/null; then ok "já existe outra chave SSH; nenhuma criada"
  else missing "nenhuma chave SSH"; fi
}
create_ssh_key() {
  [[ -t 0 ]] || die "criar a chave exige um terminal, para você digitar a senha dela"
  install -d -m 700 "$HOME/.ssh"
  ssh-keygen -t ed25519 -f "$HOME/.ssh/id_ed25519" -C "$(id -un)@$(hostname)"
}
apply_ssh() {
  change "criar ~/.ssh/id_ed25519 (a senha é pedida na hora)" create_ssh_key
  say "    Depois, cadastre ~/.ssh/id_ed25519.pub no GitHub/GitLab"
}
