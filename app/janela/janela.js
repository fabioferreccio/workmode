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

export function botao(texto, aoClicar, classe = "") {
  return criar("button", { type: "button", className: classe, onclick: aoClicar }, texto);
}

export function selo(texto, classe = "") {
  return criar("span", { className: "selo " + classe }, texto);
}

/** Cartão com título e, à direita, um selo. */
export function cartao(titulo, marca, ...conteudo) {
  return criar("section", { className: "card" }, criar("header", {}, criar("h2", {}, titulo), ...(marca ? [marca] : [])), ...conteudo);
}

/** Faixa de aviso. `tom`: ok, warning ou error. */
export function faixa(tom, ...conteudo) {
  return criar("div", { className: "card faixa " + tom, role: tom === "error" ? "alert" : "status" }, ...conteudo);
}

export function espera() {
  return criar("div", { className: "espera", role: "progressbar", "aria-label": "Em andamento" });
}

/**
 * Abas acessíveis: Tab entra nelas, e as setas andam de uma para outra.
 * `lista`: [{ nome, titulo, conta, painel }]. Devolve a barra, seguida dos painéis.
 */
export function abas(lista, atual, aoTrocar) {
  const barra = criar("div", { className: "abas", role: "tablist" });
  const partes = lista.map(({ nome, titulo, conta, painel }, indice) => {
    const aba = criar("button", { type: "button", className: "aba", role: "tab", id: "aba-" + nome, "aria-controls": "painel-" + nome,
      onclick: () => escolher(indice) }, titulo, ...(conta ? [criar("span", { className: "conta" }, String(conta))] : []));
    const corpo = criar("div", { className: "painel", role: "tabpanel", id: "painel-" + nome, "aria-labelledby": aba.id }, ...painel);
    return { nome, aba, corpo };
  });
  function escolher(indice, foco) {
    partes.forEach(({ nome, aba, corpo }, este) => {
      const ativa = este === indice;
      aba.setAttribute("aria-selected", ativa);
      aba.tabIndex = ativa ? 0 : -1;
      corpo.hidden = !ativa;
      if (ativa) aoTrocar(nome);
    });
    if (foco) partes[indice].aba.focus();
  }
  barra.append(...partes.map(({ aba }) => aba));
  barra.addEventListener("keydown", (evento) => {
    const agora = partes.findIndex(({ aba }) => aba === document.activeElement);
    const destino = { ArrowRight: agora + 1, ArrowLeft: agora - 1, Home: 0, End: partes.length - 1 }[evento.key];
    if (agora < 0 || destino === undefined) return;
    evento.preventDefault();
    escolher((destino + partes.length) % partes.length, true);
  });
  escolher(Math.max(0, partes.findIndex(({ nome }) => nome === atual)));
  return [barra, ...partes.map(({ corpo }) => corpo)];
}

/** Vai para uma aba da tela atual. */
export function irPara(nome) {
  document.getElementById("aba-" + nome)?.click();
}

/**
 * Troca `lugar` por uma pergunta na própria tela. O foco começa em "Cancelar", e Esc também desiste. Só o botão vermelho responde "sim".
 */
export function perguntar(lugar, texto, sim, aoConfirmar, aoDesistir = () => {}) {
  document.querySelector(".pergunta .desistir")?.click();
  const voltar = document.activeElement;
  const fechar = () => { pergunta.replaceWith(lugar); aoDesistir(); (voltar?.isConnected ? voltar : lugar).focus?.(); };
  const desistir = botao("Cancelar", fechar, "pequeno desistir");
  const pergunta = criar(lugar.tagName, { className: "pergunta", role: "alertdialog", "aria-label": texto }, criar("span", {}, texto),
    criar("div", { className: "botoes" }, desistir, botao(sim, aoConfirmar, "pequeno perigo")));
  pergunta.addEventListener("keydown", (evento) => { if (evento.key === "Escape") { evento.stopPropagation(); fechar(); } });
  lugar.replaceWith(pergunta);
  desistir.focus();
  pergunta.scrollIntoView({ block: "nearest" });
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
