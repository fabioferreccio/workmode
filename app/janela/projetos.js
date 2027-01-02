// A tela de "Projetos". O que foi digitado e os filtros ficam como estavam quando a tela é refeita
import { Badge, Banner, Button, Card, Filters, Search } from "./componentes.js";
import { botoes, criar, enviar, semChamarAtencao, tela, trocar } from "./janela.js";

/** Uma função por tela. */
export const telas = {};

let dados, lista, resumoDaLista;
let filtro = "all", area = "all";
// Um só, para não perder o cursor
const busca = Search({ label: "Filtrar projetos", placeholder: "Filtrar por nome, área ou branch…  ( / )", onInput: () => desenharLista() });

const lendo = () => !!document.querySelector(".espera");
const aberta = () => !!tela.querySelector(".projetos");
const plural = (numero, um, varios) => (numero === 1 ? `1 ${um}` : `${numero} ${varios}`);
const semAcento = (texto) => texto.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

function passa(projeto, daArea) {
  const procurado = semAcento(busca.value.trim());
  return (filtro === "all" || projeto[filtro]) && (area === "all" || area === daArea.name)
    && (!procurado || semAcento([projeto.name, daArea.title, projeto.head].join("\n")).includes(procurado));
}

function linha(projeto) {
  const nome = projeto.path;
  const contas = projeto.counts.map((conta) => {
    const marca = Badge({ tone: conta.tone, dot: projeto.conflict && conta.tone === "error" }, conta.text);
    marca.setAttribute("role", "img");
    marca.ariaLabel = marca.title = conta.label;
    return marca;
  });
  const abrir = (tool) => () => enviar("open", { path: projeto.path, tool });
  const semLazygit = !projeto.head ? "O projeto não pôde ser lido" : !dados.lazygit ? "O lazygit não está instalado no ambiente" : "";
  return criar("li", { className: `projeto ponto-${projeto.tone}` + (projeto.conflict ? " conflito" : "") },
    criar("span", { className: "nome", title: nome }, projeto.name),
    ...(projeto.head ? [criar("span", { className: "branch" + (projeto.loose ? " solto" : ""), title: projeto.head }, projeto.head)] : []),
    criar("span", { className: "contas" }, ...(contas.length ? contas : [criar("small", { title: projeto.summary }, projeto.head ? "Limpo" : projeto.summary)])),
    criar("span", { className: "acoes" },
      Button({ onClick: abrir("lazygit"), small: true, label: `Abrir lazygit em ${nome}`, title: semLazygit, disabled: !!semLazygit }, "lazygit"),
      Button({ onClick: abrir("terminal"), small: true, label: `Abrir terminal em ${nome}` }, ">_ Terminal")));
}

function limpar() {
  busca.value = "";
  filtro = area = "all";
  semChamarAtencao(() => telas.projects({ ...dados, quiet: false }));
  busca.focus();
}

function desenharLista() {
  if (!lista) return;
  const partes = [];
  let quantos = 0;
  for (const daArea of dados.areas) {
    const visiveis = daArea.projects.filter((projeto) => passa(projeto, daArea));
    quantos += visiveis.length;
    if (visiveis.length) partes.push(Card(Card.Header(daArea.title, Badge({}, String(visiveis.length))), criar("ul", {}, ...visiveis.map(linha))));
  }
  resumoDaLista.textContent = plural(quantos, "projeto à vista", "projetos à vista");
  if (!quantos) partes.push(criar("div", { className: "card calmo" }, criar("p", {}, "Nenhum projeto corresponde aos filtros."), Button({ onClick: limpar }, "Limpar filtros")));
  lista.replaceChildren(...partes);
}

function filtros() {
  const estados = Filters({ label: "Estado", current: filtro, onChange: (nome) => { filtro = nome; desenharLista(); } },
    { name: "all", title: "Todos", count: dados.total },
    { name: "changed", title: "Com alterações", count: dados.changed },
    { name: "conflict", title: "Conflitos", count: dados.conflicts, tone: dados.conflicts ? "error" : "" });
  const partes = [criar("div", { className: "filtrar" }, busca, estados)];
  if (dados.areas.length > 1) {
    partes.push(Filters({ label: "Área", current: area, onChange: (nome) => { area = nome; desenharLista(); } },
      { name: "all", title: "Todas as áreas" }, ...dados.areas.map(({ name, title, projects }) => ({ name, title, count: projects.length }))));
  }
  return partes;
}

function calmo(titulo, texto, ...antes) {
  return criar("div", { className: "card calmo" }, ...antes, criar("h2", {}, titulo), criar("p", {}, texto));
}

function corpo() {
  lista = undefined;
  if (dados.problem) return [Banner({ tone: dados.noProfile ? "warning" : "error" }, criar("p", {}, dados.problem))];
  if (dados.off) {
    return [calmo("Ambiente desligado", "Abrir esta janela não liga o ambiente. Ligue-o para ver os projetos.", criar("span", { className: "chave" }))];
  }
  if (!dados.total) return [calmo("Nenhum projeto", "Nenhum repositório Git em ~/projetos, até três pastas abaixo dela.")];
  if (area !== "all" && !dados.areas.some(({ name }) => name === area)) area = "all";
  // Ao filtrar, o leitor de tela ouve só quantos sobraram
  lista = criar("div", { className: "painel", "aria-live": "off" });
  resumoDaLista = criar("p", { className: "oculto", role: "status" });
  const partes = [...filtros(), resumoDaLista, lista];
  desenharLista();
  return partes;
}

telas.projects = (novos) => {
  // Refazer a tela no meio de um clique perderia o clique
  if (novos.quiet && document.querySelector("button:active")) return void setTimeout(() => telas.projects(novos), 200);
  dados = novos;
  const foco = document.activeElement, rolagem = lista?.scrollTop ?? 0, geral = tela.scrollTop;
  const hora = new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const titulo = criar("h1", dados.state ? { className: "selo ponto grande " + dados.state } : {}, dados.label || "Projetos");
  const sobre = [dados.profile && "Perfil: " + dados.profile, dados.total && plural(dados.total, "projeto", "projetos"), (dados.off || dados.problem ? "Atualizado às " : "Lido às ") + hora];
  const resumo = criar("div", { className: "resumo projetos" }, titulo, criar("small", {}, sobre.filter(Boolean).join(" · ")),
    Button({ onClick: () => enviar("refresh") }, "Atualizar"));
  const avisos = dados.notes.map((texto) => Banner({ tone: "warning", dismissible: true }, criar("div", {}, criar("p", {}, texto))));
  if (dados.result) avisos.unshift(Banner({ tone: dados.result.tone, dismissible: true }, criar("div", {}, criar("p", {}, dados.result.text))));
  const rodape = [criar("small", { className: "esquerda" }, "Só leitura · sem rede · ~/projetos")];
  if (dados.noProfile) {
    rodape.push(Button({ onClick: () => enviar("settings") }, "Configurações"), Button({ onClick: () => enviar("prepare"), variant: "primary" }, "Preparar este computador"));
  }
  rodape.push(Button({ onClick: () => enviar("close") }, "Fechar"));
  if (dados.off) rodape.push(Button({ onClick: () => enviar("on"), variant: "primary" }, "Ligar ambiente"));
  const desenhar = () => { trocar(titulo, [...avisos, ...corpo()], rodape, resumo); tela.className = lista ? "fixa" : ""; };
  if (dados.quiet) {
    semChamarAtencao(desenhar);
    // Em uma janela estreita, rola a tela inteira
    tela.scrollTop = geral;
    if (lista) lista.scrollTop = rolagem;
    const igual = (item) => item.textContent === foco.textContent && item.ariaLabel === foco.ariaLabel;
    (foco === busca ? busca : [...document.querySelectorAll("button")].find(igual))?.focus({ preventScroll: true });
  } else {
    desenhar();
  }
};

// Ao voltar do lazygit, o estado pode ser outro. Quem decide se lê de novo é o programa
window.addEventListener("focus", () => { if (aberta() && !lendo()) enviar("focus"); });

window.addEventListener("keydown", (evento) => {
  if (!aberta()) return;
  if (evento.key === "F5" || (evento.ctrlKey && evento.key.toLowerCase() === "r")) {
    // Sem isto, a página inteira seria carregada de novo
    evento.preventDefault();
    if (!lendo()) enviar("refresh");
  } else if (evento.key === "/" && document.activeElement !== busca && lista) {
    evento.preventDefault();
    busca.focus();
    busca.select();
  } else if (evento.key === "Escape" && !lendo()) {
    evento.preventDefault();
    if (!busca.value || !lista) return enviar("close");
    busca.value = "";
    desenharLista();
  }
});
