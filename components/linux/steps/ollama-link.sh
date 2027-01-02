# shellcheck shell=bash
# Acesso ao Ollama do Windows e aos modelos do perfil. Depende de: packages. Administrador: não.
# Só confere: o Ollama roda no Windows.
check_ollama_link() {
  local port tags model absent=''; port=$(get ollama.port)
  if ! tags=$(curl -fsS --noproxy '*' --max-time 3 "http://localhost:$port/api/tags" 2>/dev/null); then
    missing "o Ollama não responde em localhost:$port; abra-o no Windows"; return
  fi
  while read -r model; do grep -qF "\"$model\"" <<< "$tags" || absent+="$model "; done < <(profile models)
  if [[ -n $absent ]]; then missing "faltam modelos: $absent"; else ok "porta $port, modelos presentes"; fi
}
apply_ollama_link() { say "    Resolva no Windows: abra o Ollama ou rode o setup.ps1"; }
