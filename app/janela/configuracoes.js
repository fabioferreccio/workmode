// A tela de "Configurações": Geral, Automação e Perfis
import { abas, botao, cartao, faixa, selo } from "./antigas.js";
import { criar, enviar, tela, trocar } from "./janela.js";

/** Uma função por tela. */
export const telas = {};

let abaDasConfiguracoes = null;

const igual = (a, b) => JSON.stringify(a) === JSON.stringify(b);

telas.settings = (dados) => {
  const saved = { ...dados.saved, ollama: dados.ollama?.choice };
  abaDasConfiguracoes ??= dados.tab;
  // Só o que difere do que está valendo: voltar ao valor original desfaz a mudança
  const mudou = Object.fromEntries(Object.entries(dados.draft).filter(([chave, valor]) => !igual(valor, saved[chave])));
  const agora = (chave) => mudou[chave] ?? saved[chave];

  const salvar = botao("Salvar alterações", () => enviar("save", { draft: mudou }), "principal");
  const fechar = botao("", () => enviar("close"));
  const aviso = criar("div", { role: "status" });
  if (dados.result) aviso.append(faixa(dados.result.tone, criar("p", {}, dados.result.text)));
  const conferencias = [];
  function mudar(chave, valor) {
    mudou[chave] = valor;
    if (igual(valor, saved[chave])) delete mudou[chave];
    aviso.replaceChildren();
    conferir();
  }

  // Peças
  const cartaoSimples = (...conteudo) => criar("section", { className: "card" }, ...conteudo);
  const chave = (titulo, ajuda, ligada, aoMudar) => {
    const campo = criar("input", { type: "checkbox", className: "interruptor", role: "switch", checked: ligada, onchange: () => aoMudar(campo.checked) });
    return criar("label", { className: "linha chaveada" }, criar("span", {}, criar("strong", {}, titulo), criar("small", {}, ajuda)), campo);
  };
  const escolhas = (nome, atual, opcoes, aoMudar) => criar("fieldset", { className: "escolhas" }, ...opcoes.map(([valor, titulo, ajuda]) =>
    criar("label", {}, criar("input", { type: "radio", name: nome, checked: atual === valor, onchange: () => aoMudar(valor) }), " ",
      criar("strong", {}, titulo), criar("small", {}, ajuda))));
  const seletor = (rotulo, atual, opcoes, aoMudar) => {
    const lista = criar("select", { onchange: () => aoMudar(lista.value) }, ...opcoes.map(([valor, texto]) => criar("option", { value: valor }, texto)));
    lista.value = atual;
    return criar("label", { className: "junto" }, criar("span", {}, rotulo), lista);
  };

  // Geral
  const abrir = dados.windows ? "Abrir com o Windows" : "Abrir ao entrar na conta";
  const inicio = escolhas("iniciar", agora("turnOn"), [
    [false, "Começar desligado", "Recomendado. O computador fica leve até você ligar."],
    [true, "Ligar sozinho", dados.windows ? "Liga o WSL, o Docker e os serviços logo ao entrar." : "Sobe os contêineres e os serviços logo ao entrar."],
  ], (valor) => mudar("turnOn", valor));
  const depende = criar("small", {}, `Só vale com "${abrir}" ativado.`);
  conferencias.push(() => { inicio.disabled = !agora("startup"); depende.hidden = agora("startup"); });
  const geral = [cartao("Inicialização", null, criar("div", {},
    chave(abrir, "Mostra o ícone ao entrar na conta. Vale só para a sua.", agora("startup"), (valor) => mudar("startup", valor)),
    criar("div", { className: "linha" }, criar("strong", {}, "Ao iniciar o computador"), depende, inicio)))];

  if (dados.ollama) {
    const sistema = dados.windows ? "Iniciar com o Windows" : "Iniciar com o sistema";
    const quemCuida = escolhas("ollama", agora("ollama"), [
      ["workmode", "Controlado pelo Workmode", "Recomendado. Liga e desliga junto com o ambiente, e não inicia mais com o sistema."],
      ["system", sistema, "O padrão do Ollama. O Workmode não o liga nem o desliga."],
    ], (valor) => mudar("ollama", valor));
    quemCuida.disabled = Boolean(dados.ollama.refusal);
    const avisos = [];
    if (dados.ollama.refusal) avisos.push(criar("p", { className: "dica" }, dados.ollama.refusal));
    else if (!agora("ollama")) avisos.push(criar("p", { className: "dica" }, "Hoje ele não inicia sozinho, e o Workmode não mexe nele."));
    if (dados.ollama.systemWide) avisos.push(criar("p", { className: "dica" }, "Aqui ele é um serviço do sistema: só muda se a sua conta puder usar o sudo sem senha."));
    if (dados.ollama.cameBack) avisos.push(faixa("warning", criar("p", {}, "O Ollama voltou a iniciar com o sistema, talvez por uma atualização."),
      botao("Desativar novamente", () => enviar("ollama", { draft: mudou }), "pequeno")));
    geral.push(cartao("Ollama", null, criar("div", {}, ...avisos, quemCuida)));
  }

  // Automação: cada mudança parte do que está na tela
  const regras = () => agora("automation");
  const regra = (qual, campos) => mudar("automation", { ...regras(), [qual]: { ...regras()[qual], ...campos } });
  const minutos = [...new Set([15, 30, 60, 120, regras().idle.minutes])].sort((a, b) => a - b).map((numero) => [String(numero), `${numero} min`]);
  const fazer = escolhas("sem-uso", regras().idle.act, [
    ["pause", "Só pausar", "Padrão. Para os contêineres e descarrega os modelos. Nada é fechado."],
    ["off", "Desligar ambiente", "Devolve toda a memória. Com sessão aberta, só pausa."],
  ], (valor) => regra("idle", { act: valor }));
  const permitir = criar("input", { type: "checkbox", checked: regras().offWithSessions, onchange: () => mudar("automation", { ...regras(), offWithSessions: permitir.checked }) });
  const trava = criar("label", { className: "card faixa warning marca" }, permitir, criar("span", {}, criar("strong", {}, "Permitir desligar mesmo com sessões abertas"),
    criar("small", {}, "Fecha terminais, editores e agentes, e o que não foi salvo se perde.")));
  const horario = criar("input", { type: "time", value: regras().daily.time, required: true, onchange: () => { if (horario.value) regra("daily", { time: horario.value }); } });
  const semUso = criar("fieldset", { className: "regra" },
    seletor("Depois de", String(regras().idle.minutes), minutos, (valor) => regra("idle", { minutes: Number(valor) })), fazer);
  const rotina = criar("fieldset", { className: "regra em-linha" }, criar("label", { className: "junto" }, criar("span", {}, "Às"), horario),
    seletor("Dias", regras().daily.days, [["weekdays", "Seg a sex"], ["all", "Todos"]], (valor) => regra("daily", { days: valor })),
    seletor("Fazer", regras().daily.act, [["pause", "Só pausar"], ["off", "Desligar"]], (valor) => regra("daily", { act: valor })));
  conferencias.push(() => {
    semUso.hidden = !regras().idle.on;
    rotina.hidden = !regras().daily.on;
    trava.hidden = !["idle", "daily"].some((qual) => regras()[qual].on && regras()[qual].act === "off");
  });
  const automacao = [
    cartaoSimples(chave("Pausar ou desligar por falta de uso", "Ninguém no teclado e o ambiente parado. Uma compilação conta como uso.", regras().idle.on, (on) => regra("idle", { on })), semUso),
    cartaoSimples(chave("Pausar ou desligar em um horário", "Vale com a bandeja aberta, mesmo com você usando o computador.", regras().daily.on, (on) => regra("daily", { on })), rotina),
    trava,
  ];

  // Perfis: ativar vale na hora
  const perfis = [
    ...(dados.profiles.length ? [] : [criar("p", { className: "apagado" }, "Nenhum perfil conhecido ainda.")]),
    ...dados.profiles.map((perfil) => criar("section", { className: "card perfil" + (perfil.current ? " atual" : "") },
      criar("div", {}, criar("strong", {}, perfil.name), criar("small", { title: perfil.path }, perfil.summary ?? perfil.path),
        ...(perfil.error ? [criar("small", { className: "motivo" }, perfil.error)] : [])),
      ...(perfil.error ? [selo("Inválido", "error")] : []),
      ...(perfil.current ? [selo("Ativo", "ok ponto")] : perfil.error ? [] : [botao("Ativar", () => enviar("activate", { path: perfil.path, draft: mudou }), "pequeno")]))),
    criar("div", { className: "botoes" }, botao("Escolher arquivo de perfil…", () => enviar("pick", { draft: mudou })),
      botao("+ Criar novo perfil", () => enviar("new", { draft: mudou }))),
  ];

  function conferir() {
    conferencias.forEach((conferencia) => conferencia());
    salvar.disabled = !Object.keys(mudou).length;
    fechar.textContent = salvar.disabled ? "Fechar" : "Cancelar";
  }
  conferir();
  // Ao voltar para a janela, mostra o que mudou por fora, como um perfil recém-criado
  aoVoltar = () => enviar("focus", { draft: mudou });

  const titulo = criar("h1", { className: "oculto" }, "Configurações");
  trocar(titulo, [aviso, ...abas([
    { nome: "general", titulo: "Geral", painel: geral },
    { nome: "automation", titulo: "Automação", painel: automacao },
    { nome: "profiles", titulo: "Perfis", conta: dados.profiles.length, painel: perfis },
  ], abaDasConfiguracoes, (nome) => { abaDasConfiguracoes = nome; })], [fechar, salvar]);
  tela.className = "fixa";
};
let aoVoltar = () => {};
window.addEventListener("focus", () => aoVoltar());
