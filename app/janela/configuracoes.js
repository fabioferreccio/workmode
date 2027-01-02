// A tela de "Configurações": uma função por aba. Todas leem e mudam o mesmo rascunho
import { Badge, Banner, Button, Card, Choices, Select, Switch, Tabs } from "./componentes.js";
import { criar, enviar, semChamarAtencao, tela, trocar } from "./janela.js";

/** Uma função por tela. */
export const telas = {};

let abaAberta = null;
let aoVoltar = () => {};
window.addEventListener("focus", () => aoVoltar());

const igual = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** O que a pessoa mudou. Só o que difere do que está valendo: voltar ao valor original desfaz a mudança. */
function criarRascunho(salvo, inicial, aoMudar) {
  const mudou = Object.fromEntries(Object.entries(inicial).filter(([chave, valor]) => !igual(valor, salvo[chave])));
  const conferencias = [];
  const conferir = () => conferencias.forEach((conferencia) => conferencia());
  return {
    mudou,
    conferir,
    agora: (chave) => mudou[chave] ?? salvo[chave],
    mudar(chave, valor) {
      mudou[chave] = valor;
      if (igual(valor, salvo[chave])) delete mudou[chave];
      aoMudar();
      conferir();
    },
    /** Uma parte da tela que depende do que está marcado em outra. */
    aoConferir: (conferencia) => conferencias.push(conferencia),
  };
}

function inicializacao(dados, rascunho) {
  const abrir = dados.windows ? "Abrir com o Windows" : "Abrir ao entrar na conta";
  const inicio = Choices({ name: "iniciar", current: rascunho.agora("turnOn"), onChange: (valor) => rascunho.mudar("turnOn", valor) },
    { value: false, title: "Começar desligado", help: "Recomendado. O computador fica leve até você ligar." },
    { value: true, title: "Ligar sozinho",
      help: dados.windows ? "Liga o WSL, o Docker e os serviços logo ao entrar." : "Sobe os contêineres e os serviços logo ao entrar." });
  const depende = criar("small", {}, `Só vale com "${abrir}" ativado.`);
  rascunho.aoConferir(() => {
    inicio.disabled = !rascunho.agora("startup");
    depende.hidden = rascunho.agora("startup");
  });
  return Card(Card.Header("Inicialização"), criar("div", {},
    Switch({ label: abrir, help: "Mostra o ícone ao entrar na conta. Vale só para a sua.", checked: rascunho.agora("startup"),
      onChange: (valor) => rascunho.mudar("startup", valor) }),
    criar("div", { className: "linha" }, criar("strong", {}, "Ao iniciar o computador"), depende, inicio)));
}

function ollama(dados, rascunho) {
  const { refusal, systemWide, cameBack } = dados.ollama;
  const dica = (texto) => criar("p", { className: "dica" }, texto);
  const avisos = [];
  if (refusal) avisos.push(dica(refusal));
  else if (!rascunho.agora("ollama")) avisos.push(dica("Hoje ele não inicia sozinho, e o Workmode não mexe nele."));
  if (systemWide) avisos.push(dica("Aqui ele é um serviço do sistema: só muda se a sua conta puder usar o sudo sem senha."));
  if (cameBack) {
    avisos.push(Banner({ tone: "warning" }, criar("p", {}, "O Ollama voltou a iniciar com o sistema, talvez por uma atualização."),
      Button({ onClick: () => enviar("ollama", { draft: rascunho.mudou }), small: true }, "Desativar novamente")));
  }
  const quemCuida = Choices({ name: "ollama", current: rascunho.agora("ollama"), disabled: Boolean(refusal), onChange: (valor) => rascunho.mudar("ollama", valor) },
    { value: "workmode", title: "Controlado pelo Workmode", help: "Recomendado. Liga e desliga junto com o ambiente, e não inicia mais com o sistema." },
    { value: "system", title: dados.windows ? "Iniciar com o Windows" : "Iniciar com o sistema", help: "O padrão do Ollama. O Workmode não o liga nem o desliga." });
  return Card(Card.Header("Ollama"), criar("div", {}, ...avisos, quemCuida));
}

/** O que mudou em uma versão. */
const mudancas = ({ groups, more }) => [
  ...groups.flatMap(({ title, items }) => [criar("strong", {}, title), criar("ul", {}, ...items.map((item) => criar("li", {}, item)))]),
  ...(more ? [criar("p", {}, `E mais ${more}, na página da versão.`)] : []),
];

function versao(dados, rascunho) {
  const { installed, update } = dados;
  // Refazer a tela não fecha o que a pessoa abriu
  const nesta = criar("details", { className: "mudancas", open: Boolean(document.querySelector("details.mudancas")?.open) },
    criar("summary", {}, `O que mudou na ${installed.version}`), ...mudancas(installed.notes));
  const verificar = Button({ onClick: () => enviar("checkUpdate", { draft: rascunho.mudou }) }, "Verificar atualizações");
  const resposta = [];
  if (update) {
    const aviso = Banner({ tone: update.tone }, criar("p", {}, update.text));
    if (update.notes) {
      aviso.append(criar("div", { className: "mudancas" }, ...mudancas(update.notes)),
        Button({ onClick: () => enviar("openRelease", { draft: rascunho.mudou }), small: true }, "Abrir a página da versão"));
    }
    aviso.id = "atualizacao";
    aviso.tabIndex = -1;
    resposta.push(aviso);
  }
  return Card(Card.Header("Versão", Badge({}, installed.version)), criar("div", {}, nesta,
    Switch({ label: "Incluir pré-lançamentos", help: "Versões que ainda esperam provas em uso real.", checked: rascunho.agora("prereleases"),
      onChange: (valor) => rascunho.mudar("prereleases", valor) }),
    criar("div", { className: "linha" }, verificar,
      criar("small", { className: "dica" }, "Consulta a lista pública de versões no GitHub, só quando você clica, e não baixa nem instala nada. O pedido não leva dados seus, mas o GitHub vê o endereço de rede, como qualquer site.")),
    ...resposta));
}

const geral = (dados, rascunho) => [inicializacao(dados, rascunho), ...(dados.ollama ? [ollama(dados, rascunho)] : []), versao(dados, rascunho)];

// Cada mudança parte do que está na tela
function automacao(_, rascunho) {
  const regras = () => rascunho.agora("automation");
  const mudar = (campos) => rascunho.mudar("automation", { ...regras(), ...campos });
  const regra = (qual, campos) => mudar({ [qual]: { ...regras()[qual], ...campos } });
  const { idle, daily, offWithSessions } = regras();

  const minutos = [...new Set([15, 30, 60, 120, idle.minutes])].sort((a, b) => a - b);
  const semUso = criar("fieldset", { className: "regra" },
    Select({ label: "Depois de", current: String(idle.minutes), onChange: (valor) => regra("idle", { minutes: Number(valor) }) },
      ...minutos.map((numero) => ({ value: String(numero), title: `${numero} min` }))),
    Choices({ name: "sem-uso", current: idle.act, onChange: (act) => regra("idle", { act }) },
      { value: "pause", title: "Só pausar", help: "Padrão. Para os contêineres e descarrega os modelos. Nada é fechado." },
      { value: "off", title: "Desligar ambiente", help: "Devolve toda a memória. Com sessão aberta, só pausa." }));

  const horario = criar("input", { type: "time", value: daily.time, required: true, onchange: () => { if (horario.value) regra("daily", { time: horario.value }); } });
  const rotina = criar("fieldset", { className: "regra em-linha" }, criar("label", { className: "junto" }, criar("span", {}, "Às"), horario),
    Select({ label: "Dias", current: daily.days, onChange: (days) => regra("daily", { days }) }, { value: "weekdays", title: "Seg a sex" }, { value: "all", title: "Todos" }),
    Select({ label: "Fazer", current: daily.act, onChange: (act) => regra("daily", { act }) }, { value: "pause", title: "Só pausar" }, { value: "off", title: "Desligar" }));

  const permitir = criar("input", { type: "checkbox", checked: offWithSessions, onchange: () => mudar({ offWithSessions: permitir.checked }) });
  const trava = criar("label", { className: "card faixa warning marca" }, permitir, criar("span", {}, criar("strong", {}, "Permitir desligar mesmo com sessões abertas"),
    criar("small", {}, "Fecha terminais, editores e agentes, e o que não foi salvo se perde.")));

  rascunho.aoConferir(() => {
    semUso.hidden = !regras().idle.on;
    rotina.hidden = !regras().daily.on;
    trava.hidden = !["idle", "daily"].some((qual) => regras()[qual].on && regras()[qual].act === "off");
  });
  return [
    Card(Switch({ label: "Pausar ou desligar por falta de uso", help: "Ninguém no teclado e o ambiente parado. Uma compilação conta como uso.",
      checked: idle.on, onChange: (on) => regra("idle", { on }) }), semUso),
    Card(Switch({ label: "Pausar ou desligar em um horário", help: "Vale com a bandeja aberta, mesmo com você usando o computador.",
      checked: daily.on, onChange: (on) => regra("daily", { on }) }), rotina),
    trava,
  ];
}

// Ativar vale na hora
function perfis(dados, rascunho) {
  const pedir = (kind, extra) => () => enviar(kind, { ...extra, draft: rascunho.mudou });
  const situacao = ({ path, current, error }) => [
    ...(error ? [Badge({ tone: "error" }, "Inválido")] : []),
    ...(current ? [Badge({ tone: "ok", dot: true }, "Ativo")] : []),
    ...(current || error ? [] : [Button({ onClick: pedir("activate", { path }), small: true }, "Ativar")]),
  ];
  return [
    ...(dados.profiles.length ? [] : [criar("p", { className: "apagado" }, "Nenhum perfil conhecido ainda.")]),
    ...dados.profiles.map((perfil) => criar("section", { className: "card perfil" + (perfil.current ? " atual" : "") },
      criar("div", {}, criar("strong", {}, perfil.name), criar("small", { title: perfil.path }, perfil.summary ?? perfil.path),
        ...(perfil.error ? [criar("small", { className: "motivo" }, perfil.error)] : [])),
      ...situacao(perfil))),
    criar("div", { className: "botoes" }, Button({ onClick: pedir("pick") }, "Escolher arquivo de perfil…"), Button({ onClick: pedir("new") }, "+ Criar novo perfil")),
  ];
}

telas.settings = (dados) => {
  if (!dados.checked) return desenhar(dados);
  semChamarAtencao(() => desenhar(dados));
  const resposta = document.getElementById("atualizacao");
  resposta.focus({ preventScroll: true });
  resposta.scrollIntoView({ block: "nearest" });
};

function desenhar(dados) {
  abaAberta ??= dados.tab;
  const aviso = criar("div", { role: "status" });
  if (dados.result) aviso.append(Banner({ tone: dados.result.tone }, criar("p", {}, dados.result.text)));
  const rascunho = criarRascunho({ ...dados.saved, ollama: dados.ollama?.choice }, dados.draft, () => aviso.replaceChildren());

  const salvar = Button({ onClick: () => enviar("save", { draft: rascunho.mudou }), variant: "primary" }, "Salvar alterações");
  const fechar = Button({ onClick: () => enviar("close") }, "");
  rascunho.aoConferir(() => {
    salvar.disabled = !Object.keys(rascunho.mudou).length;
    fechar.textContent = salvar.disabled ? "Fechar" : "Cancelar";
  });
  const abas = Tabs({ current: abaAberta, onChange: (nome) => { abaAberta = nome; } },
    Tabs.Tab({ name: "general", title: "Geral" }, ...geral(dados, rascunho)),
    Tabs.Tab({ name: "automation", title: "Automação" }, ...automacao(dados, rascunho)),
    Tabs.Tab({ name: "profiles", title: "Perfis", count: dados.profiles.length }, ...perfis(dados, rascunho)));
  rascunho.conferir();
  // Ao voltar para a janela, mostra o que mudou por fora, como um perfil recém-criado
  aoVoltar = () => enviar("focus", { draft: rascunho.mudou });
  trocar(criar("h1", { className: "oculto" }, "Configurações"), [aviso, ...abas], [fechar, salvar]);
  tela.className = "fixa";
}
