// O que as janelas têm em comum. Elas só desenham a tela que recebem e devolvem o que a pessoa fez. Nenhuma regra aqui.

export const tela = document.getElementById("tela");
export const etapas = document.getElementById("etapas");
export const botoes = document.getElementById("botoes");
/** A tela está sendo refeita sem a pessoa pedir: nada de mudar o foco, a rolagem nem de falar no leitor de tela. */
let discreto = false;

/** Refaz a tela com `desenhar`, sem chamar a atenção da pessoa. */
export function semChamarAtencao(desenhar) {
  discreto = true;
  try { desenhar(); } finally { discreto = false; }
}

export function enviar(kind, extra) {
  window.__TAURI__.core.invoke("pedir", { pedido: { kind, ...extra } });
}

// Sempre com textContent: nada que venha do computador vira HTML
export function criar(nome, atributos = {}, ...filhos) {
  const item = document.createElement(nome);
  for (const [chave, valor] of Object.entries(atributos)) {
    if (chave in item) item[chave] = valor;
    else item.setAttribute(chave, valor);
  }
  item.append(...filhos);
  return item;
}

export function espera() {
  return criar("div", { className: "espera", role: "progressbar", "aria-label": "Em andamento" });
}

/** `topo`: onde o título fica, se não for sozinho. */
export function trocar(cabeca, conteudo, rodape, topo) {
  tela.className = "";
  const titulo = typeof cabeca === "string" ? criar("h1", {}, cabeca) : cabeca;
  titulo.tabIndex = -1;
  tela.replaceChildren(topo ?? titulo, ...conteudo);
  botoes.replaceChildren(...rodape);
  if (discreto) return;
  tela.scrollTop = 0;
  titulo.focus();
}
