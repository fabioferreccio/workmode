// As telas de "Detalhes". A aba aberta e o que foi expandido ficam como estavam quando a tela é refeita
import { Badge, Banner, Button, Card, Confirm, List, Meter, Tabs } from "./componentes.js";
import { botoes, criar, enviar, espera, semChamarAtencao, tela, trocar } from "./janela.js";

/** Uma função por tela. */
export const telas = {};

const ACOES = { on: "Ligar ambiente", pause: "Pausar", off: "Desligar ambiente…" };
let abaAberta = "geral";
const INTERVALO = 5000;
let proxima;

function acao(nome, estado) {
  const variant = { on: "primary", off: "danger" }[nome];
  return Button({ onClick: () => enviar(nome), variant }, nome === "on" && estado === "paused" ? "Retomar" : ACOES[nome]);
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

function ligacao(texto, aba) {
  const ir = () => { Tabs.open(aba); document.getElementById("aba-" + aba).focus(); };
  return Button({ onClick: ir, variant: "link" }, texto + " →");
}

function pararContainer(item, celula) {
  const aviso = item.foreign ? " Ele não é dos serviços do perfil, e o Ligar não o traz de volta." : "";
  const perguntar = () => Confirm({ place: celula(), text: `Parar o contêiner ${item.name}?${aviso}`, yes: "Parar contêiner", onConfirm: () => enviar("stop", { name: item.name }) });
  return Button({ onClick: perguntar, small: true }, "Parar");
}

function encerrarPrograma(parte, item, celula) {
  const text = `Encerrar ${item.name} (${parte.origin}, cerca de ${item.detail})? ${parte.endNote}`;
  const perguntar = () => Confirm({ place: celula(), text, yes: "Encerrar processo", onConfirm: () => enviar("end", { place: parte.place, name: item.name }) });
  return Button({ onClick: perguntar, small: true }, "Encerrar");
}

/** Uma linha com um botão que pergunta no lugar dela. */
function linhaComAcao(item, criarBotao) {
  let celula;
  celula = List.Item(item, ...(criarBotao ? [criarBotao(() => celula)] : []));
  return celula;
}

function visaoGeral(dados) {
  const esquerda = [], direita = [];
  if (dados.calm) esquerda.push(criar("div", { className: "card calmo" }, criar("span", { className: "chave" }), criar("p", {}, dados.calm)));
  if (dados.sessions && !dados.calm) {
    const sessoes = agrupar(dados.sessions);
    const resto = sessoes.slice(4).map((item) => List.Item(item));
    const lista = List({}, ...sessoes.slice(0, 4).map((item) => List.Item(item)));
    const todas = Button({ onClick: () => { lista.append(...resto); todas.remove(); }, variant: "link" }, "Ver todas");
    esquerda.push(Card(Card.Header("Sessões abertas", Badge({}, String(dados.sessions.length))), dados.sessions.length ? lista : List.Empty("Nenhuma sessão aberta"),
      ...(!dados.sessions.length && dados.terminal ? [Button({ onClick: () => enviar("terminal"), variant: "link" }, "Abrir terminal nos projetos →")] : []), ...(resto.length ? [todas] : [])));
  }
  if (!dados.calm) {
    const quantos = (numero, um, varios) => (numero === 0 ? `Nenhum ${um}` : numero === 1 ? `1 ${um}` : `${numero} ${varios}`);
    const modelo = dados.models.length === 1 && dados.models[0].detail ? " · " + dados.models[0].detail : "";
    esquerda.push(Card(Card.Header("Contêineres e modelos", ligacao("Gerenciar", "conteineres")),
      criar("p", { className: "curto" }, quantos(dados.containers.length, "contêiner em execução", "contêineres em execução")),
      criar("p", { className: "curto" }, quantos(dados.models.length, "modelo do Ollama carregado", "modelos do Ollama carregados") + modelo)));
  }
  for (const [titulo, nomes] of [["Serviços da conta", dados.services], ["Outras distros ligadas", dados.otherDistros]]) {
    if (nomes.length) esquerda.push(Card(Card.Header(titulo, Badge({}, String(nomes.length))), List({}, ...nomes.map((name) => List.Item({ name })))));
  }
  const maiores = dados.heavy.lists.flatMap((parte) => parte.items).sort((a, b) => b.mb - a.mb).slice(0, 3);
  direita.push(Card(Card.Header("Maiores consumidores", Button({ onClick: () => enviar("reclaim"), small: true }, "Liberar memória")),
    maiores.length ? List({ ordered: true }, ...maiores.map((item) => List.Item(item))) : List.Empty("Sem medida"), ligacao("Ver todos", "memoria")));
  if (dados.disk.size) {
    direita.push(Card(Card.Header("Disco do WSL (.vhdx)", ligacao("Compactar", "disco")), criar("p", { className: "curto" }, `${dados.disk.size} em ${dados.disk.drive}`)));
  }
  return [criar("div", { className: "lado" }, criar("div", {}, ...esquerda), criar("div", {}, ...direita))];
}

function memoriaEProcessos({ heavy }) {
  const coluna = (parte) => {
    const criarBotao = { end: (item) => (celula) => encerrarPrograma(parte, item, celula), stop: (item) => (celula) => pararContainer(item, celula) };
    const itens = parte.items.map((item) => linhaComAcao(item, criarBotao[item.action]?.(item)));
    return Card(Card.Header(parte.title), itens.length ? List({ ordered: true }, ...itens) : List.Empty(parte.empty));
  };
  return [
    criar("section", { className: "card chamada" }, criar("div", {}, criar("strong", {}, heavy.cache ?? "Liberar o que está parado"), criar("small", {}, heavy.hint)),
      Button({ onClick: () => enviar("reclaim") }, "Liberar memória")),
    ...heavy.problems.map((texto) => criar("p", { className: "motivo" }, texto)),
    criar("div", { className: "lado" }, ...heavy.lists.map(coluna)),
  ];
}

function conteineresEModelos(dados) {
  const conteineres = dados.containers.map((item) => linhaComAcao(item, (celula) => pararContainer(item, celula)));
  return [criar("div", { className: "lado" },
    Card(Card.Header("Contêineres Docker", Badge({}, String(conteineres.length))), conteineres.length ? List({ roomy: true }, ...conteineres) : List.Empty("Nenhum contêiner em execução")),
    ollama(dados))];
}

// O servidor e os modelos carregados nele
function ollama(dados) {
  const modelos = dados.models.map((item) => List.Item(item, Button({ onClick: () => enviar("unload", { name: item.name }), small: true }, "Descarregar")));
  const lista = List({ roomy: true }, ...modelos);
  const servidor = dados.ollama;
  if (!servidor) return Card(Card.Header("Ollama"), List.Empty("O Ollama não está instalado neste computador."));
  const estado = servidor.unknown ? Badge({ tone: "warning" }, "Não respondeu") : servidor.running ? Badge({ tone: "ok", dot: true }, "Ligado") : Badge({ dot: true }, "Desligado");
  const linhaDoServidor = criar("div", { className: "pontas" }, estado);
  if (!servidor.refusal) {
    const parar = () => {
      if (!dados.models.length) return enviar("server", { on: false });
      const nomes = dados.models.map((item) => item.name).join(", ");
      Confirm({ place: linhaDoServidor, text: `Parar o servidor? ${nomes} ${servidor.stopNote}.`, yes: "Parar servidor", onConfirm: () => enviar("server", { on: false }) });
    };
    linhaDoServidor.append(servidor.running ? Button({ onClick: parar, small: true }, "Parar servidor")
      : Button({ onClick: () => enviar("server", { on: true }), small: true }, "Ligar servidor"));
  }
  const frase = servidor.running ? "Servidor pronto, sem nenhum modelo carregado." : "Servidor desligado: a memória e a memória de vídeo dele estão livres.";
  return Card(Card.Header("Ollama", ...(modelos.length ? [Badge({}, String(modelos.length))] : [])), linhaDoServidor,
    ...(servidor.refusal ? [criar("small", { className: "dica" }, servidor.refusal)] : []),
    ...(modelos.length ? [lista, criar("small", { className: "dica" }, "Descarregar devolve a memória na hora e deixa o servidor pronto. O modelo volta no próximo uso.")]
      : servidor.unknown ? [] : [List.Empty(frase)]));
}

function disco({ disk }, compactado) {
  if (!disk.size) return [Card(criar("p", { className: "fraco" }, disk.refusal))];
  const partes = [criar("div", { className: "pontas" }, criar("small", {}, disk.path), criar("small", {}, `Livres em ${disk.drive} ${disk.free}`))];
  if (compactado) {
    partes.push(criar("div", { className: "card faixa ok pontas", role: "status" }, criar("span", {}, "Compactação concluída"),
      criar("strong", { className: "valor" }, `${compactado.before} → ${compactado.after}`), Badge({ tone: "ok" }, compactado.freed)));
  } else {
    partes.push(criar("p", { className: "valor" }, disk.size));
  }
  if (disk.refusal) {
    partes.push(Banner({ tone: "warning" }, criar("p", {}, disk.refusal)));
    if (disk.mustBeOff) partes.push(Button({ onClick: () => enviar("off") }, "Desligar ambiente para compactar…"));
  } else {
    partes.push(criar("div", { className: "pontas" },
      criar("small", {}, "Devolve ao Windows o espaço do que você já apagou no Linux. Nenhum arquivo é removido. Pode levar minutos: não abra o Ubuntu nem desligue o computador até terminar."),
      Button({ onClick: () => enviar("compact"), variant: compactado ? "" : "primary" }, compactado ? "Compactar de novo" : "Compactar disco (.vhdx)")));
  }
  return [Card(Card.Header("Disco virtual do WSL"), ...partes)];
}

function resultado(dados) {
  const conteudo = [criar("p", {}, dados.text)];
  if (dados.changes?.length) {
    conteudo.push(criar("dl", { className: "trocas" }, ...dados.changes.flatMap((troca) => [criar("dt", {}, troca.title),
      criar("dd", {}, troca.before + " → ", criar("strong", {}, troca.after), " (" + troca.change + ")")])));
  }
  const mais = [...(dados.steps ?? []), ...(dados.note ? [dados.note] : [])].map((texto) => criar("small", {}, texto));
  if (mais.length) conteudo.push(criar("details", {}, criar("summary", {}, "O que foi feito"), ...mais));
  return Banner({ tone: dados.tone, dismissible: true }, criar("div", {}, ...conteudo));
}

/** Trocar com o ambiente desligado é direto. Com ele ligado, pergunta e diz o que muda. */
function seletorDePerfil(dados, topo) {
  const atual = dados.profiles.find((perfil) => perfil.current)?.path ?? "";
  const seletor = criar("select", { "aria-label": "Perfil em uso", onchange: () => {
    const novo = dados.profiles.find((perfil) => perfil.path === seletor.value);
    const ir = () => enviar("profile", { path: novo.path });
    if (dados.state === "off") ir();
    else Confirm({ place: topo(), text: `Usar o perfil ${novo.name}? ${novo.change}`, yes: "Trocar perfil", onConfirm: ir, onCancel: () => { seletor.value = atual; } });
  } }, ...dados.profiles.map((perfil) => criar("option", { value: perfil.path, title: perfil.path }, "Perfil: " + perfil.name)));
  seletor.value = atual;
  return seletor;
}

telas.details = (dados) => {
  const hora = new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const titulo = criar("h1", { className: "selo ponto grande " + (dados.state === "problem" ? "error" : dados.state) }, dados.label);
  const resumo = criar("div", { className: "resumo" }, titulo, ...(dados.profiles?.length ? [seletorDePerfil(dados, () => resumo)] : []),
    criar("small", {}, "Atualizado às " + hora),
    ...(dados.terminal ? [Button({ onClick: () => enviar("terminal"), label: "Abrir terminal nos projetos", title: "Abrir terminal nos projetos" }, ">_ Terminal")] : []),
    Button({ onClick: () => enviar("refresh") }, "Atualizar"));
  const conteudo = [];
  // O resultado da compactação aparece na própria aba
  if (dados.result && !dados.result.compacted) conteudo.push(resultado(dados.result));
  if (dados.error) {
    conteudo.push(Banner({ tone: dados.noProfile ? "warning" : "error" }, criar("p", {}, dados.error)));
  } else {
    if (dados.notes.length) {
      const avisos = dados.notes.map((texto) => criar("p", {}, texto));
      if (dados.incomplete) avisos.push(Button({ onClick: () => enviar("on"), small: true }, "Ligar o que falta"));
      conteudo.push(Banner({ tone: "warning" }, ...avisos));
    }
    conteudo.push(criar("div", { className: "medidores" }, ...dados.meters.map(Meter)));
    conteudo.push(...Tabs({ current: abaAberta, onChange: (nome) => { abaAberta = nome; } },
      Tabs.Tab({ name: "geral", title: "Visão geral" }, ...visaoGeral(dados)),
      Tabs.Tab({ name: "memoria", title: "Memória & Processos" }, ...memoriaEProcessos(dados)),
      Tabs.Tab({ name: "conteineres", title: "Contêineres & Modelos", count: dados.containers.length + dados.models.length }, ...conteineresEModelos(dados)),
      Tabs.Tab({ name: "disco", title: "Disco & Manutenção" }, ...disco(dados, dados.result?.compacted))));
  }
  const esquerda = criar("div", { className: "canto" }, Button({ onClick: () => enviar("settings"), variant: "subtle" }, "Configurações"));
  if (dados.automation) esquerda.append(Button({ onClick: () => enviar("automation"), variant: "subtle", title: "Ver a automação" }, "⏱ " + dados.automation));
  const rodape = [esquerda];
  if (dados.noProfile) rodape.push(Button({ onClick: () => enviar("prepare"), variant: "primary" }, "Preparar este computador"));
  for (const nome of dados.offers ?? []) rodape.push(acao(nome, dados.state));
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
  tela.querySelectorAll("button, select, input").forEach((item) => { item.disabled = true; });
  tela.querySelector(".espera")?.remove();
  botoes.replaceChildren(criar("div", { className: "andamento", role: "status" }, criar("small", {}, dados.text), espera()));
};

telas.confirm = (dados) => {
  clearTimeout(proxima);
  const desistir = Button({ onClick: () => enviar("cancel") }, "Cancelar");
  trocar("Desligar o ambiente?", [Card(criar("p", {}, dados.lines.join("\n")))],
    [desistir, Button({ onClick: () => enviar("confirm"), variant: "danger" }, "Desligar")]);
  // O Enter cai no Cancelar
  desistir.focus();
};
window.addEventListener("keydown", (evento) => {
  if (evento.key === "Escape" && botoes.querySelector(".perigo") && tela.querySelector("h1")?.textContent === "Desligar o ambiente?") enviar("cancel");
});
