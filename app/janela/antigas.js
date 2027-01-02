// Ponte: os nomes antigos, por posição, sobre as peças de `componentes.js`. Código novo usa as peças. Cada janela que passa para elas deixa de
// importar este arquivo, e ele sai com a última.
import { Badge, Banner, Button, Card, Confirm, Tabs } from "./componentes.js";

export const botao = (texto, aoClicar, classe = "") => Object.assign(Button({ onClick: aoClicar }, texto), { className: classe });
export const selo = (texto, classe = "") => Object.assign(Badge({}, texto), { className: "selo " + classe });
export const cartao = (titulo, marca, ...conteudo) => Card(Card.Header(titulo, ...(marca ? [marca] : [])), ...conteudo);
export const faixa = (tom, ...conteudo) => Banner({ tone: tom }, ...conteudo);
export const abas = (lista, atual, aoTrocar) => Tabs({ current: atual, onChange: aoTrocar },
  ...lista.map(({ nome, titulo, conta, painel }) => Tabs.Tab({ name: nome, title: titulo, count: conta }, ...painel)));
export const perguntar = (lugar, texto, sim, aoConfirmar, aoDesistir) =>
  Confirm({ place: lugar, text: texto, yes: sim, onConfirm: aoConfirmar, onCancel: aoDesistir });
