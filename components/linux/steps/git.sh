# shellcheck shell=bash
# Nome, e-mail e branch padrão do Git, com uma identidade por área. Depende de: packages. Administrador: não.
# Linhas "arquivo<US>chave<US>valor". Nomes e e-mails nunca vão para a tela nem para o log.
wanted_git() {
  local us=$'\x1f' main="$HOME/.gitconfig" area name email key value
  for key in user.name:git.name user.email:git.email init.defaultBranch:git.defaultBranch; do
    value=$(get "${key#*:}")
    [[ -z $value ]] || printf '%s\n' "$main$us${key%%:*}$us$value"
  done
  while IFS=$us read -r area name email; do
    [[ -n $name$email ]] || continue
    printf '%s\n' "$main${us}includeIf.gitdir:~/projetos/$area/.path$us~/.gitconfig-$area"
    [[ -z $name ]] || printf '%s\n' "$main-$area${us}user.name$us$name"
    [[ -z $email ]] || printf '%s\n' "$main-$area${us}user.email$us$email"
  done < <(profile areas)
}
check_git() {
  local file key value now absent='' other=''
  linux_cmd git > /dev/null || { missing "git não instalado"; return; }
  while IFS=$'\x1f' read -r file key value; do
    now=$(git config --file "$file" --get "$key" 2>/dev/null) || true
    if [[ -z $now ]]; then absent+="$key "; elif [[ $now != "$value" ]]; then other+="$key "; fi
  done < <(wanted_git)
  if [[ -n $other ]]; then diverge "diferente do perfil: $other"
  elif [[ -n $absent ]]; then missing "falta definir: $absent"
  elif [[ -z $(get git.email) ]]; then ok "nome e e-mail vazios no perfil; nada a conferir"
  else ok; fi
}
set_git() { backup "$1"; git config --file "$1" "$2" "$3"; }
apply_git() {
  local file key value
  while IFS=$'\x1f' read -r file key value <&3; do
    if [[ $(git config --file "$file" --get "$key" 2>/dev/null) != "$value" ]]; then
      change "definir $key em ~/${file##*/}" set_git "$file" "$key" "$value"
    fi
  done 3< <(wanted_git)
}
