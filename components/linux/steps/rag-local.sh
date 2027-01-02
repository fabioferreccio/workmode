# shellcheck shell=bash
# Comando rag-local em ~/.local/bin. Depende de: packages. Administrador: não.
RAG_BIN="$HOME/.local/bin/rag-local"
check_rag_local() {
  if ! python3 -c 'import math; math.sumprod' 2>/dev/null; then diverge "exige Python 3.12 ou mais novo"
  elif [[ ! -e $RAG_BIN ]]; then missing "será instalado em ~/.local/bin"
  elif ! cmp -s "$ROOT/files/rag-local" "$RAG_BIN"; then diverge "~/.local/bin/rag-local é diferente do deste projeto"
  elif [[ ! -x $RAG_BIN ]]; then missing "sem permissão de execução"
  else ok "porta $(get ollama.port)"; fi
}
install_rag() { backup "$RAG_BIN"; install -D -m 755 "$ROOT/files/rag-local" "$RAG_BIN"; }
apply_rag_local() { change "instalar o rag-local em ~/.local/bin" install_rag; }
