// As telas de "Preparar este computador"
import { botao, cartao, criar, enviar, espera, etapas, faixa, selo, trocar } from "./janela.js";

/** Uma função por tela. */
export const telas = {};

/** `atual`: 1 a 3; 4 é tudo feito, e sem número as etapas somem. */
function mostrarEtapas(atual) {
  etapas.replaceChildren(...(atual ? ["Perfil", "Revisão", "Instalação"] : []).map((nome, i) => {
    const classe = i + 1 < atual ? "feita" : i + 1 === atual ? "atual" : "";
    const item = criar("span", { className: classe, "data-marca": classe === "feita" ? "✓" : String(i + 1) }, nome);
    if (classe === "atual") item.setAttribute("aria-current", "step");
    return item;
  }));
}
/** Até onde a pessoa chegou, para a tela de espera e a do fim. */
let etapa = 0;
function naEtapa(numero) {
  etapa = numero;
  mostrarEtapas(numero);
}

function opcao(titulo, ajuda, aoClicar, classe = "") {
  return criar("button", { type: "button", className: "opcao " + classe, onclick: aoClicar }, titulo, criar("small", {}, ajuda));
}

telas.welcome = (dados) => {
  naEtapa(0);
  const conteudo = [
    criar("p", { className: "fraco" }, dados.windows
      ? "O Workmode confere o que já existe, mostra o que falta e só instala depois que você confirmar."
      : "O Workmode cria o seu perfil e confere o que já existe. No Linux, ele não instala nada."),
  ];
  if (dados.error) conteudo.push(faixa("error", criar("p", {}, dados.error)));
  if (dados.existing) conteudo.push(opcao("Continuar com o perfil que já existe", dados.existing, () => enviar("use"), "destaque"));
  conteudo.push(
    opcao("Criar um perfil", "Algumas perguntas, quase todas já respondidas", () => enviar("new")),
    opcao("Escolher um arquivo de perfil", "Se você já tem um perfil pronto", () => enviar("pick")),
  );
  trocar("Preparar este computador", conteudo, [botao("Cancelar", () => enviar("close"))]);
};

telas.form = (dados) => {
  naEtapa(1);
  const campos = new Map();
  const respostas = () => Object.fromEntries([...campos].map(([chave, ler]) => [chave, ler()]));
  // Ao trocar o tipo da conta, só volta o que a pessoa mudou: o resto recebe os novos padrões
  const mudadas = () => Object.fromEntries(dados.questions
    .map((pergunta) => [pergunta.key, campos.get(pergunta.key)(), pergunta.default])
    .filter(([, agora, padrao]) => agora !== padrao).map(([chave, agora]) => [chave, agora]));
  const conteudo = [criar("p", { className: "fraco" }, "Dá para mudar tudo depois, no arquivo do perfil.")];
  if (dados.errors.length) conteudo.push(faixa("error", ...dados.errors.map((erro) => criar("p", {}, erro))));
  if (dados.windows) {
    const tipo = (valor, titulo, ajuda) => criar("label", {}, criar("input", {
      type: "radio", name: "tipo", checked: dados.secondary === valor,
      onchange: () => enviar("mode", { secondary: valor, answers: mudadas() }),
    }), " ", criar("strong", {}, titulo), criar("small", {}, ajuda));
    conteudo.push(cartao("Esta conta do Windows", null, criar("div", { className: "escolhas", role: "radiogroup", "aria-label": "Esta conta do Windows" },
      tipo(false, "Principal", "É a que administra o computador"),
      tipo(true, "Secundária", "Outra conta já preparou o computador"))));
  }
  const textos = [], marcas = [];
  for (const pergunta of dados.questions) {
    const valor = dados.answers[pergunta.key] ?? pergunta.default;
    const ajuda = criar("small", { id: "ajuda-" + pergunta.key }, pergunta.help);
    if (pergunta.kind === "yesNo") {
      const marca = criar("input", { type: "checkbox", checked: valor === "sim", "aria-describedby": ajuda.id });
      campos.set(pergunta.key, () => (marca.checked ? "sim" : "não"));
      marcas.push(criar("div", { className: "campo marca" }, criar("label", {}, marca, pergunta.label), ajuda));
    } else {
      const texto = criar("input", {
        type: "text", id: pergunta.key, value: valor, spellcheck: false, autocomplete: "off", "aria-describedby": ajuda.id,
      });
      if (pergunta.kind === "number") texto.inputMode = "numeric";
      campos.set(pergunta.key, () => texto.value.trim());
      textos.push(criar("div", { className: "campo" }, criar("label", { htmlFor: pergunta.key }, pergunta.label), ajuda, texto));
    }
  }
  if (textos.length) conteudo.push(cartao("Seus dados", null, criar("div", {}, ...textos)));
  if (marcas.length) conteudo.push(cartao("Opções", null, criar("div", {}, ...marcas)));
  trocar("Seu perfil", conteudo, [
    Object.assign(botao("Voltar", () => enviar("back")), { className: "esquerda" }),
    botao("Gravar e conferir", () => enviar("save", { secondary: dados.secondary, answers: respostas() }), "principal"),
  ]);
};

function nome(item) {
  return item.title || item.name;
}

function linha(item, marca) {
  const detalhes = [item.detail, ...item.changes].filter(Boolean).map((texto) => criar("small", {}, texto));
  const titulo = marca ? criar("label", {}, marca, nome(item)) : criar("strong", {}, nome(item));
  return criar("li", { className: "linha" }, titulo, ...detalhes);
}

function grupo(titulo, tom, itens, desenhar = (item) => linha(item)) {
  if (!itens.length) return [];
  const total = selo(itens.length === 1 ? "1 item" : itens.length + " itens", tom);
  return [cartao(titulo, total, criar("ul", {}, ...itens.map(desenhar)))];
}

telas.review = (dados) => {
  naEtapa(2);
  const marcas = new Map();
  const de = (estado) => dados.items.filter((item) => item.state === estado);
  const comMarca = (item) => {
    const marca = criar("input", { type: "checkbox" });
    marcas.set(item.name, marca);
    return linha(item, marca);
  };
  const prontos = de("ok");
  const conteudo = [
    criar("p", { className: "fraco" }, dados.manual
      ? "Nada é instalado no Linux: resolva o que falta e repita, ou siga se não precisar."
      : "Nada foi alterado até aqui. Confira antes de continuar."),
    ...grupo("Com problema", "error", de("failed")),
    ...grupo(dados.manual ? "Falta" : "Vai ser instalado ou configurado", "azul", de("absent")),
    ...grupo("Diferente do perfil: marque o que pode ser trocado", "warning", de("different"), comMarca),
  ];
  if (prontos.length) conteudo.push(faixa("ok", criar("p", {}, "Já está certo, e fica como está: " + prontos.map(nome).join(", "))));
  const trocados = () => [...marcas].filter(([, marca]) => marca.checked).map(([chave]) => chave);
  trocar("O que foi encontrado", conteudo, [
    Object.assign(botao("Cancelar", () => enviar("back")), { className: "esquerda" }),
    botao(dados.manual ? "Continuar e ligar" : "Instalar o que falta", () => {
      etapa = 3;
      enviar("apply", { overwrite: trocados() });
    }, "principal"),
  ]);
};

telas.busy = (dados) => {
  mostrarEtapas(etapa);
  trocar("Um momento", [criar("section", { className: "card" }, criar("p", {}, dados.text), espera(),
    criar("small", {}, "Pode levar alguns minutos."))], []);
};

telas.end = (dados) => {
  mostrarEtapas(etapa && dados.tone === "ok" ? 4 : etapa);
  const textos = { retry: "Tentar de novo", back: "Voltar ao início", forget: "Não continuar depois" };
  const selos = { ok: "Pronto", warning: "Atenção", error: "Erro" };
  trocar(dados.title, [
    criar("p", {}, selo(selos[dados.tone], "ponto " + dados.tone)),
    criar("section", { className: "card" }, ...dados.lines.map((texto) => criar("p", {}, texto))),
    ...grupo("Ficou como estava ou ainda falta", "warning", dados.items),
  ], [
    ...dados.buttons.map((chave) => botao(textos[chave], () => enviar(chave))),
    botao(dados.buttons.includes("forget") ? "Entendi" : "Fechar", () => enviar("close"), "principal"),
  ]);
};
