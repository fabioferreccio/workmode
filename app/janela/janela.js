// O que as janelas têm em comum. Elas só desenham a tela que recebem e devolvem o que a pessoa fez. Nenhuma regra aqui.
"use strict";

const tela = document.getElementById("tela");
const etapas = document.getElementById("etapas");
const botoes = document.getElementById("botoes");
/** Uma função por tela. Cada arquivo acrescenta as suas. */
const telas = {};

function enviar(kind, extra) {
  window.__TAURI__.core.invoke("pedir", { pedido: { kind, ...extra } });
}

// Sempre com textContent: nada que venha do computador vira HTML
function criar(nome, atributos = {}, ...filhos) {
  const item = document.createElement(nome);
  for (const [chave, valor] of Object.entries(atributos)) {
    if (chave in item) item[chave] = valor;
    else item.setAttribute(chave, valor);
  }
  item.append(...filhos);
  return item;
}

function botao(texto, aoClicar, classe = "") {
  return criar("button", { type: "button", className: classe, onclick: aoClicar }, texto);
}

function selo(texto, classe = "") {
  return criar("span", { className: "selo " + classe }, texto);
}

/** Cartão com título e, à direita, um selo. */
function cartao(titulo, marca, ...conteudo) {
  return criar("section", { className: "card" }, criar("header", {}, criar("h2", {}, titulo), ...(marca ? [marca] : [])), ...conteudo);
}

/** Faixa de aviso. `tom`: ok, warning ou error. */
function faixa(tom, ...conteudo) {
  return criar("div", { className: "card faixa " + tom, role: tom === "error" ? "alert" : "status" }, ...conteudo);
}

function espera() {
  return criar("div", { className: "espera", role: "progressbar", "aria-label": "Em andamento" });
}

/** `topo`: onde o título fica, se não for sozinho. */
function trocar(cabeca, conteudo, rodape, topo) {
  const titulo = typeof cabeca === "string" ? criar("h1", {}, cabeca) : cabeca;
  titulo.tabIndex = -1;
  tela.replaceChildren(topo ?? titulo, ...conteudo);
  botoes.replaceChildren(...rodape);
  tela.scrollTop = 0;
  titulo.focus();
}

// Chamada pelo programa
window.mostrar = (dados) => telas[dados.kind](dados);

// Só depois de todos os arquivos
window.addEventListener("DOMContentLoaded", () => enviar("ready"));
