// As telas de "Preparar este computador"
import { Badge, Banner, Button, Card, Choices, Field, Option } from "./componentes.js";
import { criar, enviar, espera, etapas, trocar } from "./janela.js";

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

telas.welcome = (dados) => {
  naEtapa(0);
  const conteudo = [
    criar("p", { className: "fraco" }, dados.windows
      ? "O Workmode confere o que já existe, mostra o que falta e só instala depois que você confirmar."
      : "O Workmode cria o seu perfil e confere o que já existe. No Linux, ele não instala nada."),
  ];
  if (dados.error) conteudo.push(Banner({ tone: "error" }, criar("p", {}, dados.error)));
  if (dados.existing) conteudo.push(Option({ help: dados.existing, onClick: () => enviar("use"), highlight: true }, "Continuar com o perfil que já existe"));
  conteudo.push(
    Option({ help: "Algumas perguntas, quase todas já respondidas", onClick: () => enviar("new") }, "Criar um perfil"),
    Option({ help: "Se você já tem um perfil pronto", onClick: () => enviar("pick") }, "Escolher um arquivo de perfil"),
  );
  trocar("Preparar este computador", conteudo, [Button({ onClick: () => enviar("close") }, "Cancelar")]);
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
  if (dados.errors.length) conteudo.push(Banner({ tone: "error" }, ...dados.errors.map((erro) => criar("p", {}, erro))));
  if (dados.windows) {
    const label = "Esta conta do Windows";
    const trocarTipo = (secondary) => enviar("mode", { secondary, answers: mudadas() });
    conteudo.push(Card(Card.Header(label), Choices({ name: "tipo", label, current: dados.secondary, onChange: trocarTipo },
      { value: false, title: "Principal", help: "É a que administra o computador" },
      { value: true, title: "Secundária", help: "Outra conta já preparou o computador" })));
  }
  const textos = [], marcas = [];
  for (const pergunta of dados.questions) {
    const valor = dados.answers[pergunta.key] ?? pergunta.default;
    const { key, label, help } = pergunta;
    if (pergunta.kind === "yesNo") {
      marcas.push(Field({ id: key, label, help, inline: true }, (ajuda) => {
        const marca = criar("input", { type: "checkbox", checked: valor === "sim", "aria-describedby": ajuda });
        campos.set(key, () => (marca.checked ? "sim" : "não"));
        return marca;
      }));
    } else {
      textos.push(Field({ id: key, label, help }, (ajuda) => {
        const texto = criar("input", { type: "text", value: valor, spellcheck: false, autocomplete: "off", "aria-describedby": ajuda });
        if (pergunta.kind === "number") texto.inputMode = "numeric";
        campos.set(key, () => texto.value.trim());
        return texto;
      }));
    }
  }
  if (textos.length) conteudo.push(Card(Card.Header("Seus dados"), criar("div", {}, ...textos)));
  if (marcas.length) conteudo.push(Card(Card.Header("Opções"), criar("div", {}, ...marcas)));
  trocar("Seu perfil", conteudo, [
    Button({ onClick: () => enviar("back"), apart: true }, "Voltar"),
    Button({ onClick: () => enviar("save", { secondary: dados.secondary, answers: respostas() }), variant: "primary" }, "Gravar e conferir"),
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
  const total = Badge({ tone: tom }, itens.length === 1 ? "1 item" : itens.length + " itens");
  return [Card(Card.Header(titulo, total), criar("ul", {}, ...itens.map(desenhar)))];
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
    ...grupo(dados.manual ? "Falta" : "Vai ser instalado ou configurado", "info", de("absent")),
    ...grupo("Diferente do perfil: marque o que pode ser trocado", "warning", de("different"), comMarca),
  ];
  if (prontos.length) conteudo.push(Banner({ tone: "ok" }, criar("p", {}, "Já está certo, e fica como está: " + prontos.map(nome).join(", "))));
  const trocados = () => [...marcas].filter(([, marca]) => marca.checked).map(([chave]) => chave);
  const aplicar = () => {
    etapa = 3;
    enviar("apply", { overwrite: trocados() });
  };
  trocar("O que foi encontrado", conteudo, [
    Button({ onClick: () => enviar("back"), apart: true }, "Cancelar"),
    Button({ onClick: aplicar, variant: "primary" }, dados.manual ? "Continuar e ligar" : "Instalar o que falta"),
  ]);
};

telas.busy = (dados) => {
  mostrarEtapas(etapa);
  trocar("Um momento", [Card(criar("p", {}, dados.text), espera(), criar("small", {}, "Pode levar alguns minutos."))], []);
};

telas.end = (dados) => {
  mostrarEtapas(etapa && dados.tone === "ok" ? 4 : etapa);
  const textos = { retry: "Tentar de novo", back: "Voltar ao início", forget: "Não continuar depois" };
  const selos = { ok: "Pronto", warning: "Atenção", error: "Erro" };
  trocar(dados.title, [
    criar("p", {}, Badge({ tone: dados.tone, dot: true }, selos[dados.tone])),
    Card(...dados.lines.map((texto) => criar("p", {}, texto))),
    ...grupo("Ficou como estava ou ainda falta", "warning", dados.items),
  ], [
    ...dados.buttons.map((chave) => Button({ onClick: () => enviar(chave) }, textos[chave])),
    Button({ onClick: () => enviar("close"), variant: "primary" }, dados.buttons.includes("forget") ? "Entendi" : "Fechar"),
  ]);
};
