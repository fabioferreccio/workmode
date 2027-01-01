// Só desenha a tela que recebe e devolve o que a pessoa fez. Nenhuma regra aqui.
"use strict";

const tela = document.getElementById("tela");
const botoes = document.getElementById("botoes");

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

function botao(texto, aoClicar, principal) {
  return criar("button", { type: "button", className: principal ? "principal" : "", onclick: aoClicar }, texto);
}

function trocar(titulo, tom, conteudo, rodape) {
  const cabeca = criar("h1", { tabIndex: -1, className: tom }, titulo);
  tela.replaceChildren(cabeca, ...conteudo);
  botoes.replaceChildren(...rodape);
  tela.scrollTop = 0;
  cabeca.focus();
}

function opcao(titulo, ajuda, aoClicar) {
  return criar("button", { type: "button", className: "opcao", onclick: aoClicar }, titulo, criar("small", {}, ajuda));
}

function inicio(dados) {
  const conteudo = [
    criar("p", {}, dados.windows
      ? "O Workmode confere o que já existe, mostra o que falta e só instala depois que você confirmar."
      : "O Workmode cria o seu perfil e confere o que já existe. No Linux, ele não instala nada."),
  ];
  if (dados.error) conteudo.push(criar("p", { className: "erro", role: "alert" }, dados.error));
  if (dados.existing) conteudo.push(opcao("Continuar com o perfil que já existe", dados.existing, () => enviar("use")));
  conteudo.push(
    opcao("Criar um perfil", "Algumas perguntas, quase todas já respondidas", () => enviar("new")),
    opcao("Escolher um arquivo de perfil", "Se você já tem um perfil pronto", () => enviar("pick")),
  );
  trocar("Preparar este computador", "", conteudo, [botao("Cancelar", () => enviar("close"))]);
}

function formulario(dados) {
  const campos = new Map();
  const respostas = () => Object.fromEntries([...campos].map(([chave, ler]) => [chave, ler()]));
  // Ao trocar o tipo da conta, só volta o que a pessoa mudou: o resto recebe os novos padrões
  const mudadas = () => Object.fromEntries(dados.questions
    .map((pergunta) => [pergunta.key, campos.get(pergunta.key)(), pergunta.default])
    .filter(([, agora, padrao]) => agora !== padrao).map(([chave, agora]) => [chave, agora]));
  const conteudo = [criar("p", { className: "fraco" }, "Dá para mudar tudo depois, no arquivo do perfil.")];
  if (dados.errors.length) {
    conteudo.push(criar("div", { role: "alert" }, ...dados.errors.map((erro) => criar("p", { className: "erro" }, erro))));
  }
  let secundaria = dados.secondary;
  if (dados.windows) {
    const tipo = (valor, texto) => criar("label", {}, criar("input", {
      type: "radio", name: "tipo", checked: secundaria === valor,
      onchange: () => enviar("mode", { secondary: valor, answers: mudadas() }),
    }), " " + texto);
    conteudo.push(criar("fieldset", {}, criar("legend", {}, "Esta conta do Windows"),
      tipo(false, "É a principal, que administra o computador"),
      tipo(true, "É secundária: outra conta já preparou o computador")));
  }
  for (const pergunta of dados.questions) {
    const valor = dados.answers[pergunta.key] ?? pergunta.default;
    const ajuda = criar("small", { id: "ajuda-" + pergunta.key }, pergunta.help);
    if (pergunta.kind === "yesNo") {
      const marca = criar("input", { type: "checkbox", checked: valor === "sim", "aria-describedby": ajuda.id });
      campos.set(pergunta.key, () => (marca.checked ? "sim" : "não"));
      conteudo.push(criar("div", { className: "campo marca" }, criar("label", {}, marca, pergunta.label), ajuda));
    } else {
      const texto = criar("input", {
        type: "text", id: pergunta.key, value: valor, spellcheck: false, autocomplete: "off", "aria-describedby": ajuda.id,
      });
      if (pergunta.kind === "number") texto.inputMode = "numeric";
      campos.set(pergunta.key, () => texto.value.trim());
      conteudo.push(criar("div", { className: "campo" },
        criar("label", { htmlFor: pergunta.key }, pergunta.label), ajuda, texto));
    }
  }
  trocar("Seu perfil", "", conteudo, [
    botao("Voltar", () => enviar("back")),
    botao("Gravar e conferir", () => enviar("save", { secondary: secundaria, answers: respostas() }), true),
  ]);
}

function nome(item) {
  return item.title || item.name;
}

function linha(item, marca) {
  const detalhes = [item.detail, ...item.changes].filter(Boolean).map((texto) => criar("small", {}, texto));
  const titulo = marca ? criar("label", {}, marca, nome(item)) : nome(item);
  return criar("li", { className: "linha" }, titulo, ...detalhes);
}

function grupo(titulo, itens, desenhar = (item) => linha(item)) {
  return itens.length ? [criar("h2", {}, titulo), criar("ul", {}, ...itens.map(desenhar))] : [];
}

function lista(dados) {
  const marcas = new Map();
  const de = (estado) => dados.items.filter((item) => item.state === estado);
  const comMarca = (item) => {
    const marca = criar("input", { type: "checkbox" });
    marcas.set(item.name, marca);
    return linha(item, marca);
  };
  const prontos = de("ok");
  const conteudo = [
    criar("p", {}, dados.manual
      ? "Nada é instalado no Linux: resolva o que falta e repita, ou siga se não precisar."
      : "Nada foi alterado até aqui. Confira antes de continuar."),
    ...grupo(dados.manual ? "Falta" : "Vai ser instalado ou configurado", de("absent")),
    ...grupo("Com problema", de("failed")),
    ...grupo("Diferente do perfil: marque o que pode ser trocado", de("different"), comMarca),
  ];
  if (prontos.length) {
    conteudo.push(criar("h2", {}, "Já está certo, e fica como está"), criar("p", {}, prontos.map(nome).join(", ")));
  }
  const trocados = () => [...marcas].filter(([, marca]) => marca.checked).map(([chave]) => chave);
  trocar("O que foi encontrado", "", conteudo, [
    botao("Cancelar", () => enviar("back")),
    botao(dados.manual ? "Continuar e ligar" : "Instalar o que falta", () => enviar("apply", { overwrite: trocados() }), true),
  ]);
}

function espera(dados) {
  trocar("Um momento", "", [criar("p", {}, dados.text), criar("div", { className: "espera", role: "progressbar", "aria-label": "Em andamento" })], []);
}

function fim(dados) {
  const textos = { retry: "Tentar de novo", back: "Voltar ao início", forget: "Não continuar depois" };
  trocar(dados.title, dados.tone, [
    ...dados.lines.map((texto) => criar("p", {}, texto)),
    ...grupo("Ficou como estava ou ainda falta", dados.items),
  ], [
    ...dados.buttons.map((chave) => botao(textos[chave], () => enviar(chave))),
    botao(dados.buttons.includes("forget") ? "Entendi" : "Fechar", () => enviar("close"), true),
  ]);
}

const telas = { welcome: inicio, form: formulario, review: lista, busy: espera, end: fim };

// Chamada pelo programa
window.mostrar = (dados) => telas[dados.kind](dados);

enviar("ready");
