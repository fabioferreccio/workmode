// As peças das janelas. Cada uma recebe opções com nome e as partes que vão dentro dela. Nenhuma regra e nenhum pedido ao programa aqui
import { criar } from "./janela.js";

/** `variant`: primary, danger, subtle ou link. `small`: cabe em uma linha de lista. `apart`: no rodapé, fica à esquerda, longe dos outros. */
export function Button({ onClick, variant, small, apart, label, title, disabled = false }, text) {
  const classes = [{ primary: "principal", danger: "perigo", subtle: "sutil", link: "ligacao" }[variant], small && "pequeno", apart && "esquerda"];
  return criar("button", { type: "button", className: classes.filter(Boolean).join(" "), onclick: onClick, disabled,
    ...(label && { ariaLabel: label }), ...(title && { title }) }, text);
}

/** `tone`: ok, info, warning ou error. `dot`: um ponto antes do texto. */
export function Badge({ tone, dot }, text) {
  return criar("span", { className: ["selo", tone === "info" ? "azul" : tone, dot && "ponto"].filter(Boolean).join(" ") }, text);
}

export function Card(...parts) {
  return criar("section", { className: "card" }, ...parts);
}
/** O título e, à direita, um selo ou um botão. */
Card.Header = (title, ...side) => criar("header", {}, criar("h2", {}, title), ...side);

/** Faixa de aviso. `dismissible`: ganha o botão de fechar. */
export function Banner({ tone, dismissible }, ...parts) {
  const banner = criar("div", { className: "card faixa " + tone, role: tone === "error" ? "alert" : "status" }, ...parts);
  if (dismissible) {
    banner.classList.add("dispensavel");
    banner.append(criar("button", { type: "button", className: "fechar", "aria-label": "Dispensar o aviso", onclick: () => banner.remove() }, "×"));
  }
  return banner;
}

/** Um número com a barra. Sem `percent`, não há barra. `muted`: não há o que medir. */
export function Meter({ title, value, total, percent, tone = "", caption, muted }) {
  const bar = criar("div", { className: "nivel " + tone, role: "meter", "aria-label": title });
  for (const [key, number] of [["min", 0], ["max", 100], ["now", percent ?? 0]]) bar.setAttribute("aria-value" + key, number);
  bar.style.setProperty("--parte", (percent ?? 0) + "%");
  bar.hidden = percent === undefined;
  const card = Card(criar("h2", {}, title),
    criar("p", { className: "valor" + (muted ? " apagado" : "") }, value, ...(total ? [criar("small", {}, " " + total)] : [])),
    bar, criar("small", { title: caption }, caption));
  card.classList.add("medidor");
  return card;
}

/** `ordered`: a ordem diz algo, como em um ranking. `roomy`: linhas altas, para as que têm botão. */
export function List({ ordered, roomy } = {}, ...items) {
  return criar(ordered ? "ol" : "ul", roomy ? { className: "altas" } : {}, ...items);
}
/** O nome, o detalhe e, à direita, as ações. */
List.Item = ({ name, detail }, ...actions) =>
  criar("li", { className: "item" }, criar("span", { title: name }, name), ...(detail ? [criar("small", {}, detail)] : []), ...actions);
List.Empty = (text) => criar("p", { className: "apagado" }, text);

/**
 * Um campo de formulário com a ajuda ligada a ele, para o leitor de tela. `control` recebe o id da ajuda e devolve o campo.
 * `inline`: a caixa de marcar fica dentro do rótulo.
 */
export function Field({ id, label, help, inline }, control) {
  const note = criar("small", { id: "ajuda-" + id }, help);
  const input = control(note.id);
  if (inline) return criar("div", { className: "campo marca" }, criar("label", {}, input, label), note);
  input.id = id;
  return criar("div", { className: "campo" }, criar("label", { htmlFor: id }, label), note, input);
}

/** Um caminho a seguir, no lugar de um botão simples, quando a escolha pede explicação. `highlight`: o mais provável. */
export function Option({ help, onClick, highlight }, title) {
  return criar("button", { type: "button", className: "opcao" + (highlight ? " destaque" : ""), onclick: onClick }, title, criar("small", {}, help));
}

/** Liga e desliga, com a explicação ao lado. `onChange` recebe como ficou. */
export function Switch({ label, help, checked, onChange }) {
  const input = criar("input", { type: "checkbox", className: "interruptor", role: "switch", checked, onchange: () => onChange(input.checked) });
  return criar("label", { className: "linha chaveada" }, criar("span", {}, criar("strong", {}, label), criar("small", {}, help)), input);
}

/** Uma escolha entre poucas opções explicadas, cada uma em um cartão: `{ value, title, help }`. `label`: para o leitor de tela. */
export function Choices({ name, label, current, onChange, disabled = false }, ...options) {
  return criar("fieldset", { className: "escolhas", disabled, ...(label && { role: "radiogroup", ariaLabel: label }) }, ...options.map(({ value, title, help }) =>
    criar("label", {}, criar("input", { type: "radio", name, checked: current === value, onchange: () => onChange(value) }), " ",
      criar("strong", {}, title), criar("small", {}, help))));
}

/** Uma lista que abre, com o rótulo na mesma linha: `{ value, title }`. */
export function Select({ label, current, onChange }, ...options) {
  const select = criar("select", { onchange: () => onChange(select.value) }, ...options.map(({ value, title }) => criar("option", { value }, title)));
  select.value = current;
  return criar("label", { className: "junto" }, criar("span", {}, label), select);
}

/** Campo de busca, sem botão de enviar: filtra enquanto a pessoa digita. */
export function Search({ label, placeholder, onInput }) {
  return criar("input", { type: "search", className: "busca", ariaLabel: label, placeholder, autocomplete: "off", spellcheck: false, oninput: onInput });
}

/** Botões em que um fica marcado. Não são abas: o que muda é a lista logo abaixo. `count`: o número ao lado, inclusive zero. */
export function Filters({ label, current, onChange }, ...options) {
  const buttons = options.map(({ name, title, count, tone }) => criar("button", { type: "button", className: "filtro", ariaPressed: String(name === current),
    onclick: (event) => {
      for (const button of buttons) button.ariaPressed = String(button === event.currentTarget);
      onChange(name);
    } }, title, ...(count === undefined ? [] : [criar("span", { className: "conta " + (tone ?? "") }, String(count))])));
  return criar("div", { className: "filtros", role: "group", ariaLabel: label }, ...buttons);
}

/**
 * Abas acessíveis: Tab entra nelas, e as setas andam de uma para outra. Guarda qual está aberta e avisa em `onChange`.
 * Devolve a barra, seguida dos painéis.
 */
export function Tabs({ current, onChange }, ...tabs) {
  const bar = criar("div", { className: "abas", role: "tablist" });
  function choose(index, focus) {
    tabs.forEach(({ name, tab, panel }, each) => {
      const active = each === index;
      tab.setAttribute("aria-selected", active);
      tab.tabIndex = active ? 0 : -1;
      panel.hidden = !active;
      if (active) onChange(name);
    });
    if (focus) tabs[index].tab.focus();
  }
  tabs.forEach(({ tab }, index) => { tab.onclick = () => choose(index); });
  bar.append(...tabs.map(({ tab }) => tab));
  bar.addEventListener("keydown", (event) => {
    const now = tabs.findIndex(({ tab }) => tab === document.activeElement);
    const next = { ArrowRight: now + 1, ArrowLeft: now - 1, Home: 0, End: tabs.length - 1 }[event.key];
    if (now < 0 || next === undefined) return;
    event.preventDefault();
    choose((next + tabs.length) % tabs.length, true);
  });
  choose(Math.max(0, tabs.findIndex(({ name }) => name === current)));
  return [bar, ...tabs.map(({ panel }) => panel)];
}
/** `count`: o número ao lado do título; zero não aparece. */
Tabs.Tab = ({ name, title, count }, ...content) => {
  const tab = criar("button", { type: "button", className: "aba", role: "tab", id: "aba-" + name, "aria-controls": "painel-" + name },
    title, ...(count ? [criar("span", { className: "conta" }, String(count))] : []));
  const panel = criar("div", { className: "painel", role: "tabpanel", id: "painel-" + name, "aria-labelledby": tab.id }, ...content);
  return { name, tab, panel };
};
/** Abre uma aba da tela atual. */
Tabs.open = (name) => document.getElementById("aba-" + name)?.click();

/**
 * Troca `place` por uma pergunta na própria tela. O foco começa em "Cancelar", e Esc também desiste. Só o botão vermelho responde "sim".
 */
export function Confirm({ place, text, yes, onConfirm, onCancel = () => {} }) {
  document.querySelector(".pergunta .desistir")?.click();
  const back = document.activeElement;
  const close = () => { question.replaceWith(place); onCancel(); (back?.isConnected ? back : place).focus?.(); };
  const cancel = Button({ onClick: close, small: true }, "Cancelar");
  cancel.classList.add("desistir");
  const question = criar(place.tagName, { className: "pergunta", role: "alertdialog", "aria-label": text }, criar("span", {}, text),
    criar("div", { className: "botoes" }, cancel, Button({ onClick: onConfirm, variant: "danger", small: true }, yes)));
  question.addEventListener("keydown", (event) => { if (event.key === "Escape") { event.stopPropagation(); close(); } });
  place.replaceWith(question);
  cancel.focus();
  question.scrollIntoView({ block: "nearest" });
}
