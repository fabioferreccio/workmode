// A tela de "Configurações"
"use strict";

telas.settings = (dados) => {
  const { saved } = dados;
  // Só o que difere do que está valendo: voltar ao valor original desfaz a mudança
  const mudou = Object.fromEntries(Object.entries(dados.draft).filter(([chave, valor]) => valor !== saved[chave]));
  const agora = (chave) => mudou[chave] ?? saved[chave];
  const abrir = dados.windows ? "Abrir com o Windows" : "Abrir ao entrar na conta";

  const salvar = botao("Salvar alterações", () => enviar("save", { draft: mudou }), "principal");
  const fechar = botao("", () => enviar("close"));
  const aviso = criar("div", { role: "status" });
  if (dados.result) aviso.append(faixa(dados.result.tone, criar("p", {}, dados.result.text)));
  function mudar(chave, valor) {
    mudou[chave] = valor;
    if (valor === saved[chave]) delete mudou[chave];
    aviso.replaceChildren();
    conferir();
  }

  const chave = criar("input", { type: "checkbox", className: "interruptor", role: "switch", checked: agora("startup"), onchange: () => mudar("startup", chave.checked) });
  const escolha = (valor, titulo, ajuda) => criar("label", {}, criar("input", {
    type: "radio", name: "iniciar", checked: agora("turnOn") === valor, onchange: () => mudar("turnOn", valor),
  }), " ", criar("strong", {}, titulo), criar("small", {}, ajuda));
  const escolhas = criar("fieldset", { className: "escolhas" },
    escolha(false, "Começar desligado", "Recomendado. O computador fica leve até você ligar."),
    escolha(true, "Ligar sozinho", dados.windows ? "Liga o WSL, o Docker e os serviços logo ao entrar." : "Sobe os contêineres e os serviços logo ao entrar."));
  const depende = criar("small", {}, `Só vale com "${abrir}" ativado.`);

  const lista = criar("select", { id: "perfil", onchange: () => mudar("profile", lista.value) },
    ...dados.profiles.map((perfil) => criar("option", { value: perfil.path }, `${perfil.name}  (${perfil.path})`)));
  if (agora("profile")) lista.value = agora("profile");
  else lista.prepend(criar("option", { value: "", selected: true, disabled: true }, "Nenhum escolhido"));
  const estado = criar("span");
  const motivo = criar("small", { className: "motivo" });

  function conferir() {
    const perfil = dados.profiles.find((item) => item.path === lista.value);
    estado.replaceChildren(...(perfil ? [perfil.error ? selo("Inválido", "error") : selo("Válido", "ok")] : []));
    motivo.textContent = perfil?.error ?? "";
    escolhas.disabled = !agora("startup");
    depende.hidden = agora("startup");
    salvar.disabled = !Object.keys(mudou).length;
    fechar.textContent = salvar.disabled ? "Fechar" : "Cancelar";
  }
  conferir();
  // Ao voltar para a janela, mostra o que mudou por fora, como um perfil recém-criado
  aoVoltar = () => enviar("focus", { draft: mudou });

  trocar("Configurações", [
    aviso,
    cartao("Inicialização", null, criar("div", {},
      criar("label", { className: "linha chaveada" }, criar("span", {}, criar("strong", {}, abrir),
        criar("small", {}, "Mostra o ícone ao entrar na conta. Vale só para a sua.")), chave),
      criar("div", { className: "linha" }, criar("strong", {}, "Ao iniciar o computador"), depende, escolhas))),
    cartao("Perfil ativo", estado,
      criar("div", { className: "campo" }, criar("label", { htmlFor: "perfil", className: "oculto" }, "Perfil ativo"), lista, motivo),
      criar("div", { className: "botoes" },
        botao("Escolher arquivo…", () => enviar("pick", { draft: mudou })),
        botao("+ Criar novo perfil", () => enviar("new", { draft: mudou })))),
  ], [fechar, salvar]);
};
let aoVoltar = () => {};
window.addEventListener("focus", () => aoVoltar());
