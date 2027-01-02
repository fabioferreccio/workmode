// No lugar do programa: guarda o que a página pede e anota qualquer erro dela
window.pedidos = [];
window.erros = [];
window.__TAURI__ = { core: { invoke: (_, { pedido }) => { window.pedidos.push(pedido); } } };
window.addEventListener("error", (evento) => window.erros.push(evento.message));
window.addEventListener("unhandledrejection", (evento) => window.erros.push(String(evento.reason)));
window.addEventListener("securitypolicyviolation", (evento) => window.erros.push("política de conteúdo: " + evento.violatedDirective));
// A espera de 5 s entre consultas passa em 50 ms
const esperar = window.setTimeout.bind(window);
window.setTimeout = (acao, tempo, ...resto) => esperar(acao, tempo >= 5000 ? tempo / 100 : tempo, ...resto);
