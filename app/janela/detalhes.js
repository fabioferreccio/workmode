// As telas de "Detalhes". A aba aberta e o que foi expandido ficam como estavam quando a tela é refeita
import { abas, botao, botoes, cartao, criar, enviar, espera, faixa, irPara, perguntar, selo, semChamarAtencao, tela, trocar } from "./janela.js";

/** Uma função por tela. */
export const telas = {};

const ACOES = { on: "Ligar ambiente", pause: "Pausar", off: "Desligar ambiente…" };
let abaAberta = "geral";
const INTERVALO = 5000;
let proxima;

function acao(nome, classe) {
  return botao(nome === "on" && estadoAtual === "paused" ? "Retomar" : ACOES[nome], () => enviar(nome), classe);
}
let estadoAtual = "";

// Os três medidores do topo
function medidor(dados) {
  const valor = criar("p", { className: "valor" + (dados.muted ? " apagado" : "") }, dados.value,
    ...(dados.total ? [criar("small", {}, " " + dados.total)] : []));
  const nivel = criar("div", { className: "nivel " + (dados.tone ?? ""), role: "meter", "aria-label": dados.title });
  for (const [chave, numero] of [["min", 0], ["max", 100], ["now", dados.percent ?? 0]]) nivel.setAttribute("aria-value" + chave, numero);
  nivel.style.setProperty("--parte", (dados.percent ?? 0) + "%");
  nivel.hidden = dados.percent === undefined;
  return criar("section", { className: "card medidor" }, criar("h2", {}, dados.title), valor, nivel, criar("small", { title: dados.caption }, dados.caption));
}

function itemDaLista(item, ...direita) {
  return criar("li", { className: "item" }, criar("span", { title: item.name }, item.name), ...(item.detail ? [criar("small", {}, item.detail)] : []), ...direita);
}

/** Cinco terminais são uma linha só: "bash (5)". */
function agrupar(sessoes) {
  const grupos = new Map();
  for (const { name, detail } of sessoes) {
    const chave = name + "|" + detail;
    grupos.set(chave, { name, detail, quantas: (grupos.get(chave)?.quantas ?? 0) + 1 });
  }
  return [...grupos.values()].map(({ name, detail, quantas }) => ({ name: quantas > 1 ? `${name} (${quantas})` : name, detail }));
}

function vazio(texto) {
  return criar("p", { className: "apagado" }, texto);
}

function ligacao(texto, aba) {
  return botao(texto + " →", () => { irPara(aba); document.getElementById("aba-" + aba).focus(); }, "ligacao");
}

function pararContainer(item, celula) {
  const aviso = item.foreign ? " Ele não é dos serviços do perfil, e o Ligar não o traz de volta." : "";
  return botao("Parar", () => perguntar(celula(), `Parar o contêiner ${item.name}?${aviso}`, "Parar contêiner", () => enviar("stop", { name: item.name })), "pequeno");
}

function encerrarPrograma(parte, item, celula) {
  const texto = `Encerrar ${item.name} (${parte.origin}, cerca de ${item.detail})? ${parte.endNote}`;
  return botao("Encerrar", () => perguntar(celula(), texto, "Encerrar processo", () => enviar("end", { place: parte.place, name: item.name })), "pequeno");
}

/** Uma linha com um botão que pergunta no lugar dela. */
function linhaComAcao(item, criarBotao) {
  let celula;
  celula = itemDaLista(item, ...(criarBotao ? [criarBotao(() => celula)] : []));
  return celula;
}

function visaoGeral(dados) {
  const esquerda = [], direita = [];
  if (dados.calm) esquerda.push(criar("div", { className: "card calmo" }, criar("span", { className: "chave" }), criar("p", {}, dados.calm)));
  if (dados.sessions && !dados.calm) {
    const sessoes = agrupar(dados.sessions);
    const resto = sessoes.slice(4).map((item) => itemDaLista(item));
    const lista = criar("ul", {}, ...sessoes.slice(0, 4).map((item) => itemDaLista(item)));
    const todas = botao("Ver todas", () => { lista.append(...resto); todas.remove(); }, "ligacao");
    esquerda.push(cartao("Sessões abertas", selo(String(dados.sessions.length)), dados.sessions.length ? lista : vazio("Nenhuma sessão aberta"),
      ...(!dados.sessions.length && dados.terminal ? [botao("Abrir terminal nos projetos →", () => enviar("terminal"), "ligacao")] : []), ...(resto.length ? [todas] : [])));
  }
  if (!dados.calm) {
    const quantos = (numero, um, varios) => (numero === 0 ? `Nenhum ${um}` : numero === 1 ? `1 ${um}` : `${numero} ${varios}`);
    const modelo = dados.models.length === 1 && dados.models[0].detail ? " · " + dados.models[0].detail : "";
    esquerda.push(cartao("Contêineres e modelos", ligacao("Gerenciar", "conteineres"),
      criar("p", { className: "curto" }, quantos(dados.containers.length, "contêiner em execução", "contêineres em execução")),
      criar("p", { className: "curto" }, quantos(dados.models.length, "modelo do Ollama carregado", "modelos do Ollama carregados") + modelo)));
  }
  for (const [titulo, nomes] of [["Serviços da conta", dados.services], ["Outras distros ligadas", dados.otherDistros]]) {
    if (nomes.length) esquerda.push(cartao(titulo, selo(String(nomes.length)), criar("ul", {}, ...nomes.map((name) => itemDaLista({ name })))));
  }
  const maiores = dados.heavy.lists.flatMap((parte) => parte.items).sort((a, b) => b.mb - a.mb).slice(0, 3);
  direita.push(cartao("Maiores consumidores", botao("Liberar memória", () => enviar("reclaim"), "pequeno"),
    maiores.length ? criar("ol", {}, ...maiores.map((item) => itemDaLista(item))) : vazio("Sem medida"), ligacao("Ver todos", "memoria")));
  if (dados.disk.size) {
    direita.push(cartao("Disco do WSL (.vhdx)", ligacao("Compactar", "disco"), criar("p", { className: "curto" }, `${dados.disk.size} em ${dados.disk.drive}`)));
  }
  return [criar("div", { className: "lado" }, criar("div", {}, ...esquerda), criar("div", {}, ...direita))];
}

function memoriaEProcessos({ heavy }) {
  const coluna = (parte) => {
    const criarBotao = { end: (item) => (celula) => encerrarPrograma(parte, item, celula), stop: (item) => (celula) => pararContainer(item, celula) };
    const itens = parte.items.map((item) => linhaComAcao(item, criarBotao[item.action]?.(item)));
    return cartao(parte.title, null, itens.length ? criar("ol", {}, ...itens) : vazio(parte.empty));
  };
  return [
    criar("section", { className: "card chamada" }, criar("div", {}, criar("strong", {}, heavy.cache ?? "Liberar o que está parado"), criar("small", {}, heavy.hint)),
      botao("Liberar memória", () => enviar("reclaim"))),
    ...heavy.problems.map((texto) => criar("p", { className: "motivo" }, texto)),
    criar("div", { className: "lado" }, ...heavy.lists.map(coluna)),
  ];
}

function conteineresEModelos(dados) {
  const conteineres = dados.containers.map((item) => linhaComAcao(item, (celula) => pararContainer(item, celula)));
  return [criar("div", { className: "lado" },
    cartao("Contêineres Docker", selo(String(conteineres.length)), conteineres.length ? criar("ul", { className: "altas" }, ...conteineres) : vazio("Nenhum contêiner em execução")),
    ollama(dados))];
}

// O servidor e os modelos carregados nele
function ollama(dados) {
  const modelos = dados.models.map((item) => itemDaLista(item, botao("Descarregar", () => enviar("unload", { name: item.name }), "pequeno")));
  const lista = criar("ul", { className: "altas" }, ...modelos);
  const servidor = dados.ollama;
  if (!servidor) return cartao("Ollama", null, vazio("O Ollama não está instalado neste computador."));
  const estado = servidor.unknown ? selo("Não respondeu", "warning") : servidor.running ? selo("Ligado", "ok ponto") : selo("Desligado", "ponto");
  const linhaDoServidor = criar("div", { className: "pontas" }, estado);
  if (!servidor.refusal) {
    const parar = () => {
      if (!dados.models.length) return enviar("server", { on: false });
      const nomes = dados.models.map((item) => item.name).join(", ");
      perguntar(linhaDoServidor, `Parar o servidor? ${nomes} ${servidor.stopNote}.`, "Parar servidor", () => enviar("server", { on: false }));
    };
    linhaDoServidor.append(servidor.running ? botao("Parar servidor", parar, "pequeno") : botao("Ligar servidor", () => enviar("server", { on: true }), "pequeno"));
  }
  const frase = servidor.running ? "Servidor pronto, sem nenhum modelo carregado." : "Servidor desligado: a memória e a memória de vídeo dele estão livres.";
  return cartao("Ollama", modelos.length ? selo(String(modelos.length)) : null, linhaDoServidor,
    ...(servidor.refusal ? [criar("small", { className: "dica" }, servidor.refusal)] : []),
    ...(modelos.length ? [lista, criar("small", { className: "dica" }, "Descarregar devolve a memória na hora e deixa o servidor pronto. O modelo volta no próximo uso.")]
      : servidor.unknown ? [] : [vazio(frase)]));
}

function disco({ disk }, compactado) {
  if (!disk.size) return [criar("section", { className: "card" }, criar("p", { className: "fraco" }, disk.refusal))];
  const partes = [criar("div", { className: "pontas" }, criar("small", {}, disk.path), criar("small", {}, `Livres em ${disk.drive} ${disk.free}`))];
  if (compactado) {
    partes.push(criar("div", { className: "card faixa ok pontas", role: "status" }, criar("span", {}, "Compactação concluída"),
      criar("strong", { className: "valor" }, `${compactado.before} → ${compactado.after}`), selo(compactado.freed, "ok")));
  } else {
    partes.push(criar("p", { className: "valor" }, disk.size));
  }
  if (disk.refusal) {
    partes.push(faixa("warning", criar("p", {}, disk.refusal)));
    if (disk.mustBeOff) partes.push(botao("Desligar ambiente para compactar…", () => enviar("off")));
  } else {
    partes.push(criar("div", { className: "pontas" },
      criar("small", {}, "Devolve ao Windows o espaço do que você já apagou no Linux. Nenhum arquivo é removido. Pode levar minutos: não abra o Ubuntu nem desligue o computador até terminar."),
      botao(compactado ? "Compactar de novo" : "Compactar disco (.vhdx)", () => enviar("compact"), compactado ? "" : "principal")));
  }
  return [cartao("Disco virtual do WSL", null, ...partes)];
}

function resultado(dados) {
  const conteudo = [criar("p", {}, dados.text)];
  if (dados.changes?.length) {
    conteudo.push(criar("dl", { className: "trocas" }, ...dados.changes.flatMap((troca) => [criar("dt", {}, troca.title),
      criar("dd", {}, troca.before + " → ", criar("strong", {}, troca.after), " (" + troca.change + ")")])));
  }
  const mais = [...(dados.steps ?? []), ...(dados.note ? [dados.note] : [])].map((texto) => criar("small", {}, texto));
  if (mais.length) conteudo.push(criar("details", {}, criar("summary", {}, "O que foi feito"), ...mais));
  const aviso = faixa(dados.tone, criar("div", {}, ...conteudo), criar("button", { type: "button", className: "fechar", "aria-label": "Dispensar o aviso", onclick: () => aviso.remove() }, "×"));
  aviso.classList.add("dispensavel");
  return aviso;
}

/** Trocar com o ambiente desligado é direto. Com ele ligado, pergunta e diz o que muda. */
function seletorDePerfil(dados, topo) {
  const atual = dados.profiles.find((perfil) => perfil.current)?.path ?? "";
  const seletor = criar("select", { "aria-label": "Perfil em uso", onchange: () => {
    const novo = dados.profiles.find((perfil) => perfil.path === seletor.value);
    const ir = () => enviar("profile", { path: novo.path });
    if (dados.state === "off") ir();
    else perguntar(topo(), `Usar o perfil ${novo.name}? ${novo.change}`, "Trocar perfil", ir, () => { seletor.value = atual; });
  } }, ...dados.profiles.map((perfil) => criar("option", { value: perfil.path, title: perfil.path }, "Perfil: " + perfil.name)));
  seletor.value = atual;
  return seletor;
}

telas.details = (dados) => {
  estadoAtual = dados.state;
  const hora = new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const titulo = criar("h1", { className: "selo ponto grande " + (dados.state === "problem" ? "error" : dados.state) }, dados.label);
  const resumo = criar("div", { className: "resumo" }, titulo, ...(dados.profiles?.length ? [seletorDePerfil(dados, () => resumo)] : []),
    criar("small", {}, "Atualizado às " + hora),
    ...(dados.terminal ? [Object.assign(botao(">_ Terminal", () => enviar("terminal")), { ariaLabel: "Abrir terminal nos projetos", title: "Abrir terminal nos projetos" })] : []),
    botao("Atualizar", () => enviar("refresh")));
  const conteudo = [];
  // O resultado da compactação aparece na própria aba
  if (dados.result && !dados.result.compacted) conteudo.push(resultado(dados.result));
  if (dados.error) {
    conteudo.push(faixa(dados.noProfile ? "warning" : "error", criar("p", {}, dados.error)));
  } else {
    if (dados.notes.length) {
      const avisos = dados.notes.map((texto) => criar("p", {}, texto));
      if (dados.incomplete) avisos.push(botao("Ligar o que falta", () => enviar("on"), "pequeno"));
      conteudo.push(faixa("warning", ...avisos));
    }
    conteudo.push(criar("div", { className: "medidores" }, ...dados.meters.map(medidor)));
    conteudo.push(...abas([
      { nome: "geral", titulo: "Visão geral", painel: visaoGeral(dados) },
      { nome: "memoria", titulo: "Memória & Processos", painel: memoriaEProcessos(dados) },
      { nome: "conteineres", titulo: "Contêineres & Modelos", conta: dados.containers.length + dados.models.length, painel: conteineresEModelos(dados) },
      { nome: "disco", titulo: "Disco & Manutenção", painel: disco(dados, dados.result?.compacted) },
    ], abaAberta, (nome) => { abaAberta = nome; }));
  }
  const esquerda = criar("div", { className: "canto" }, botao("Configurações", () => enviar("settings"), "sutil"));
  if (dados.automation) esquerda.append(criar("button", { type: "button", className: "sutil", title: "Ver a automação", onclick: () => enviar("automation") }, "⏱ " + dados.automation));
  const rodape = [esquerda];
  if (dados.noProfile) rodape.push(botao("Preparar este computador", () => enviar("prepare"), "principal"));
  for (const nome of dados.offers ?? []) rodape.push(acao(nome, { on: "principal", off: "perigo" }[nome]));
  trocar(titulo, conteudo, rodape, resumo);
  tela.className = dados.error ? "" : "fixa";
  if (dados.error) clearTimeout(proxima);
  else agendar();
};

// Atualizar sozinho. O intervalo conta a partir da resposta: uma consulta lenta não faz fila
function agendar() {
  clearTimeout(proxima);
  proxima = setTimeout(() => { if (ocupada()) agendar(); else enviar("tick"); }, INTERVALO);
}

/** Refazer a tela agora atrapalharia: há uma pergunta aberta, um clique no meio, uma lista aberta ou um texto selecionado. */
function ocupada() {
  return document.hidden || !!document.querySelector(".pergunta, button:active, select:focus, .espera") || !getSelection().isCollapsed;
}

/** Sem os das abas escondidas, que têm botões iguais. */
function focaveis() {
  return [...document.querySelectorAll("button, select")].filter((item) => item.offsetParent);
}

/** O mesmo botão antes e depois de refazer a tela: o texto dele e o da linha em que está. */
function mesmoBotao(item) {
  return item.tagName + "|" + (item.ariaLabel || item.id || item.textContent) + "|" + (item.closest("li")?.firstChild.textContent ?? "");
}

telas.same = agendar;

telas.fresh = ({ screen }) => {
  if (ocupada()) return agendar();
  const foco = document.activeElement;
  const marca = foco && foco !== document.body ? mesmoBotao(foco) : null;
  const noTitulo = foco?.tagName === "H1";
  const rolagem = () => [tela, tela.querySelector(".painel:not([hidden])")];
  const alturas = rolagem().map((parte) => parte?.scrollTop ?? 0);
  semChamarAtencao(() => telas.details(screen));
  // Os avisos já foram lidos quando apareceram
  tela.querySelectorAll(".faixa").forEach((parte) => parte.removeAttribute("role"));
  rolagem().forEach((parte, indice) => { if (parte) parte.scrollTop = alturas[indice]; });
  const destino = noTitulo ? tela.querySelector("h1") : focaveis().find((item) => mesmoBotao(item) === marca);
  destino?.focus({ preventScroll: true });
};

// Mantém a tela à vista, com tudo desabilitado, e mostra a etapa no rodapé
telas.progress = (dados) => {
  clearTimeout(proxima);
  tela.querySelectorAll("button, select").forEach((item) => { item.disabled = true; });
  tela.querySelector(".espera")?.remove();
  botoes.replaceChildren(criar("div", { className: "andamento", role: "status" }, criar("small", {}, dados.text), espera()));
};

telas.confirm = (dados) => {
  clearTimeout(proxima);
  const desistir = botao("Cancelar", () => enviar("cancel"));
  trocar("Desligar o ambiente?", [criar("section", { className: "card" }, criar("p", {}, dados.lines.join("\n")))],
    [desistir, botao("Desligar", () => enviar("confirm"), "perigo")]);
  // O Enter cai no Cancelar
  desistir.focus();
};
window.addEventListener("keydown", (evento) => {
  if (evento.key === "Escape" && botoes.querySelector(".perigo") && tela.querySelector("h1")?.textContent === "Desligar o ambiente?") enviar("cancel");
});
