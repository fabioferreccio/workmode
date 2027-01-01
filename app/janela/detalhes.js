// As telas de "Detalhes"
"use strict";

const ACOES = { on: "Ligar ambiente", pause: "Pausar", off: "Desligar ambiente…" };

function acao(nome, classe) {
  return botao(ACOES[nome], () => enviar(nome), classe);
}

function memoria(dados) {
  const conteudo = [criar("p", { className: "valor" }, dados.value), criar("small", {}, dados.caption)];
  if (dados.percent !== undefined) {
    const nivel = criar("div", { className: "nivel " + dados.tone, role: "meter", "aria-label": dados.title });
    for (const [chave, valor] of [["min", 0], ["max", 100], ["now", dados.percent]]) nivel.setAttribute("aria-value" + chave, valor);
    nivel.style.setProperty("--parte", dados.percent + "%");
    conteudo.push(nivel);
  }
  return cartao(dados.title, null, ...conteudo);
}

function lista(dados) {
  if (!dados.items.length) return criar("section", { className: "card faixa" }, criar("p", { className: "apagado" }, dados.empty));
  const itens = dados.items.map((item) => criar("li", { className: "item" },
    criar("span", {}, item.name), ...(item.detail ? [criar("small", {}, item.detail)] : [])));
  return cartao(dados.title, selo(String(dados.items.length)), criar("ul", {}, ...itens));
}

// "Maior consumo de memória", com o botão que libera sem fechar nada
function consumo(dados) {
  const coluna = (parte) => {
    const itens = parte.items.map((item) => criar("li", { className: "item" }, criar("span", {}, item.name), criar("small", {}, item.detail)));
    return criar("div", {}, criar("h3", {}, parte.title),
      itens.length ? criar("ol", {}, ...itens) : criar("p", { className: "apagado" }, parte.empty));
  };
  const avisos = dados.problems.map((texto) => criar("p", { className: "motivo" }, texto));
  return cartao("Maior consumo de memória", botao("Liberar memória", () => enviar("reclaim")), criar("small", { className: "dica" }, dados.hint),
    criar("div", { className: "lado" }, ...dados.lists.map(coluna)),
    ...(dados.cache ? [criar("small", { className: "dica" }, dados.cache)] : []), ...avisos);
}

function resultado(dados) {
  const conteudo = [criar("p", {}, dados.text)];
  if (dados.changes?.length) {
    conteudo.push(criar("dl", { className: "trocas" }, ...dados.changes.flatMap((troca) => [criar("dt", {}, troca.title),
      criar("dd", {}, troca.before + " → ", criar("strong", {}, troca.after), " (" + troca.change + ")")])));
  }
  if (dados.steps) conteudo.push(...dados.steps.map((texto) => criar("small", {}, texto)));
  if (dados.note) conteudo.push(criar("small", { className: "nota" }, dados.note));
  return faixa(dados.tone, ...conteudo);
}

telas.details = (dados) => {
  const hora = new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const titulo = criar("h1", { className: "selo ponto grande " + (dados.state === "problem" ? "error" : dados.state) }, dados.label);
  const resumo = criar("div", { className: "resumo" }, titulo,
    criar("small", {}, [dados.profile && "Perfil: " + dados.profile, "Atualizado às " + hora].filter(Boolean).join(" · ")),
    botao("Atualizar", () => enviar("refresh"), "sutil"));
  const conteudo = [];
  if (dados.result) conteudo.push(resultado(dados.result));
  if (dados.error) {
    conteudo.push(faixa(dados.noProfile ? "warning" : "error", criar("p", {}, dados.error)));
  } else {
    if (dados.notes.length) {
      const avisos = dados.notes.map((texto) => criar("p", {}, texto));
      if (dados.incomplete) avisos.push(botao("Ligar o que falta", () => enviar("on")));
      conteudo.push(faixa("warning", ...avisos));
    }
    conteudo.push(criar("div", { className: "lado" }, memoria(dados.used), memoria(dados.free)));
    conteudo.push(consumo(dados.heavy));
    if (dados.calm) conteudo.push(criar("div", { className: "card calmo" }, criar("span", { className: "chave" }), criar("p", {}, dados.calm)));
    conteudo.push(...dados.lists.map(lista));
  }
  const rodape = [botao("Configurações", () => enviar("settings"), "sutil esquerda")];
  if (dados.noProfile) rodape.push(botao("Preparar este computador", () => enviar("prepare"), "principal"));
  for (const nome of dados.offers ?? []) rodape.push(acao(nome, { on: "principal", off: "perigo" }[nome]));
  trocar(titulo, conteudo, rodape, resumo);
};

// Mantém a tela à vista, com tudo desabilitado, e mostra a etapa no rodapé
telas.progress = (dados) => {
  tela.querySelectorAll("button").forEach((item) => { item.disabled = true; });
  tela.querySelector(".espera")?.remove();
  botoes.replaceChildren(criar("div", { className: "andamento", role: "status" }, criar("small", {}, dados.text), espera()));
};

telas.confirm = (dados) => {
  const desistir = botao("Cancelar", () => enviar("cancel"));
  trocar("Desligar o ambiente?", [criar("section", { className: "card" }, criar("p", {}, dados.lines.join("\n")))],
    [desistir, botao("Desligar", () => enviar("confirm"), "perigo")]);
  // O Enter cai no Cancelar
  desistir.focus();
};
window.addEventListener("keydown", (evento) => {
  if (evento.key === "Escape" && botoes.querySelector(".perigo") && tela.querySelector("h1")?.textContent === "Desligar o ambiente?") enviar("cancel");
});
