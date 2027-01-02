// O que as janelas precisam fazer, do ponto de vista da pessoa. Nenhuma função das páginas é chamada, só as duas que o programa chama:
// `mostrar` e `irPara`. Assim o roteiro vale também depois de reorganizar os arquivos.
(async () => {
  const feito = [];
  const tudo = (seletor) => [...document.querySelectorAll(seletor)];
  const visivel = (item) => item.getClientRects().length > 0;
  const botoes = (texto) => tudo("button").filter((item) => visivel(item) && item.textContent.trim() === texto);
  const clicar = (texto, qual = 0) => { 
    const botao = botoes(texto)[qual];
    exigir(botao, `não há o botão "${texto}"`);
    // Um clique de verdade também leva o foco
    botao.focus({ preventScroll: true });
    botao.click();
  };
  const tecla = (key, item = document.activeElement) => item.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  const dormir = (tempo) => new Promise((pronto) => setTimeout(pronto, tempo));
  const exigir = (certo, problema) => { if (!certo) throw new Error(problema); };
  const igual = (agora, esperado) => exigir(JSON.stringify(agora) === JSON.stringify(esperado), `era ${JSON.stringify(esperado)}, veio ${JSON.stringify(agora)}`);
  const pedido = () => pedidos.at(-1);
  const conferir = async (nome, acao) => {
    pedidos.length = erros.length = 0;
    let problema = "";
    try { await acao(); } catch (erro) { problema = erro.message; }
    feito.push([nome, problema || erros.join("; ")]);
  };
  const { detalhes, desligado, semPerfil, desligar, configuracoes, inicio, formulario, revisao, fim } = cenas;

  // Como o programa: nada é mostrado antes de a página avisar. Os módulos podem terminar depois de a página carregar
  for (let vez = 0; vez < 200 && !pedidos.length; vez++) await dormir(25);
  const aoAbrir = [...pedidos], errosAoAbrir = [...erros];
  await conferir("a página avisa que está pronta", async () => { igual(errosAoAbrir, []); igual(aoAbrir, [{ kind: "ready" }]); });
  for (const [nome, cena] of Object.entries(cenas)) {
    await conferir("desenha " + nome, async () => {
      mostrar(cena);
      exigir(tudo("h1").length === 1, "falta o título");
      exigir(!/undefined|null|NaN|\[object/.test(document.body.innerText), "há um valor vazio à vista");
      const sem = tudo("button, input, select").filter((item) => !(item.textContent || item.ariaLabel || item.labels?.length || item.closest("label")));
      exigir(!sem.length, "controle sem nome: " + sem.map((item) => item.outerHTML).join());
      if (fotos) await fotografar(nome);
    });
  }

  await conferir("texto do computador nunca vira HTML", async () => {
    const nome = "<img src=x onerror=alert(1)><b>x</b>";
    mostrar({ ...detalhes, containers: [{ name: nome, detail: nome, foreign: true }], notes: [nome] });
    irPara("conteineres");
    exigir(!document.querySelector("#tela img, #tela b"), "o nome virou HTML");
    exigir(document.body.innerText.includes(nome), "o nome não aparece");
  });
  await conferir("a política de conteúdo recusa um script na página", async () => {
    window.invadiu = false;
    const script = document.createElement("script");
    script.textContent = "window.invadiu = true";
    document.body.append(script);
    await dormir(20);
    exigir(!window.invadiu, "o script rodou");
    exigir(erros.length > 0, "a recusa não foi anotada");
    erros.length = 0;
  });

  await conferir("as setas andam pelas abas", async () => {
    mostrar(detalhes);
    irPara("geral");
    const abas = tudo("[role=tab]");
    abas[0].focus();
    for (const [key, destino] of [["ArrowRight", 1], ["ArrowLeft", 0], ["ArrowLeft", abas.length - 1], ["Home", 0], ["End", abas.length - 1]]) {
      tecla(key);
      exigir(document.activeElement === abas[destino] && abas[destino].ariaSelected === "true", key + " não foi para a aba certa");
      igual(tudo("[role=tabpanel]").filter(visivel).map((painel) => painel.id), [abas[destino].getAttribute("aria-controls")]);
      igual(abas.filter((aba) => aba.tabIndex === 0).length, 1);
    }
  });
  await conferir("a aba aberta fica quando a tela é refeita", async () => {
    irPara("disco");
    mostrar(detalhes);
    exigir(document.getElementById("aba-disco").ariaSelected === "true", "voltou para outra aba");
  });

  await conferir("perguntar: o foco começa em Cancelar, e Esc desiste", async () => {
    mostrar(detalhes);
    irPara("conteineres");
    clicar("Parar");
    exigir(document.querySelector("[role=alertdialog]"), "não perguntou");
    igual(document.activeElement.textContent, "Cancelar");
    tecla("Escape");
    exigir(!document.querySelector("[role=alertdialog]"), "a pergunta ficou");
    igual(document.activeElement.textContent, "Parar");
    igual(pedidos, []);
  });
  await conferir("perguntar: só o botão vermelho responde sim", async () => {
    clicar("Parar");
    clicar("Parar contêiner");
    igual(pedidos, [{ kind: "stop", name: detalhes.containers[0].name }]);
  });
  await conferir("encerrar um programa manda o lugar e o nome", async () => {
    mostrar(detalhes);
    irPara("memoria");
    clicar("Encerrar");
    clicar("Encerrar processo");
    igual(pedidos, [{ kind: "end", place: "environment", name: "node" }]);
  });
  await conferir("desligar: o foco começa em Cancelar, e Esc cancela", async () => {
    mostrar(desligar);
    igual(document.activeElement.textContent, "Cancelar");
    tecla("Escape");
    igual(pedidos, [{ kind: "cancel" }]);
    clicar("Desligar");
    igual(pedido(), { kind: "confirm" });
  });

  await conferir("ao vivo: mantém foco, rolagem e aba", async () => {
    const muitos = { ...detalhes, containers: Array.from({ length: 30 }, (_, i) => ({ name: "servico-" + i, detail: "x", foreign: false })) };
    mostrar(muitos);
    irPara("conteineres");
    const painel = () => tudo("[role=tabpanel]").find(visivel);
    painel().scrollTop = 300;
    botoes("Parar")[10].focus({ preventScroll: true });
    igual(painel().scrollTop, 300);
    mostrar({ kind: "fresh", screen: { ...muitos, containers: muitos.containers.slice(1) } });
    igual(document.activeElement.closest("li").firstChild.textContent, "servico-10");
    igual(painel().id, "painel-conteineres");
    igual(painel().scrollTop, 300);
  });
  await conferir("ao vivo: o foco não cai em um botão igual de uma aba escondida", async () => {
    mostrar(detalhes);
    irPara("conteineres");
    // O mesmo contêiner também tem um "Parar" na aba da memória
    botoes("Parar")[1].focus();
    mostrar({ kind: "fresh", screen: detalhes });
    igual(document.activeElement.closest("[role=tabpanel]")?.id, "painel-conteineres");
    igual(document.activeElement.closest("li").firstChild.textContent, "postgres-dev");
  });
  await conferir("ao vivo: não atrapalha uma pergunta aberta", async () => {
    mostrar(detalhes);
    irPara("conteineres");
    clicar("Parar");
    await dormir(200);
    igual(pedidos, []);
    mostrar({ kind: "fresh", screen: desligado });
    exigir(document.querySelector("[role=alertdialog]"), "a pergunta sumiu");
    clicar("Cancelar");
  });
  await conferir("ao vivo: uma consulta por vez, e só depois da resposta", async () => {
    getSelection().removeAllRanges();
    await dormir(200);
    igual(pedidos, [{ kind: "tick" }]);
    mostrar({ kind: "same" });
    await dormir(200);
    igual(pedidos.length, 2);
  });
  await conferir("em andamento: tudo desabilitado e nenhuma consulta", async () => {
    mostrar(detalhes);
    mostrar({ kind: "progress", text: "Parando" });
    exigir(tudo("#tela button, #tela select").every((item) => item.disabled), "há um botão ativo");
    exigir(document.querySelector("[role=progressbar]"), "falta o sinal de espera");
    await dormir(200);
    igual(pedidos, []);
  });
  await conferir("sem perfil, oferece preparar o computador", async () => {
    mostrar(semPerfil);
    clicar("Preparar este computador");
    igual(pedidos, [{ kind: "prepare" }]);
  });

  await conferir("configurações: só salva o que mudou", async () => {
    mostrar(configuracoes);
    irPara("general");
    const salvar = botoes("Salvar alterações")[0];
    exigir(salvar.disabled && botoes("Fechar").length, "nada mudou, e dá para salvar");
    const chave = tudo("[role=switch]").find(visivel);
    chave.click();
    exigir(!salvar.disabled && botoes("Cancelar").length, "mudou, e não dá para salvar");
    chave.click();
    exigir(salvar.disabled, "voltou ao que era, e ainda dá para salvar");
    chave.click();
    salvar.click();
    igual(pedidos, [{ kind: "save", draft: { startup: !configuracoes.saved.startup } }]);
  });
  await conferir("configurações: o programa leva para a automação", async () => {
    irPara("automation");
    exigir(document.getElementById("aba-automation").ariaSelected === "true", "não foi");
  });

  await conferir("preparar: as escolhas do começo", async () => {
    mostrar(inicio);
    for (const [titulo, kind] of [["Continuar com o perfil que já existe", "use"], ["Criar um perfil", "new"], ["Escolher um arquivo de perfil", "pick"]]) {
      tudo("button").find((item) => item.firstChild.textContent === titulo).click();
      igual(pedido(), { kind });
    }
  });
  await conferir("preparar: o formulário devolve as respostas", async () => {
    mostrar(formulario);
    document.getElementById("memoria").value = " 6 ";
    clicar("Gravar e conferir");
    igual(pedido(), { kind: "save", secondary: false, answers: { "git-email": "ruim", memoria: "6", gpu: "sim" } });
  });
  await conferir("preparar: só troca o que a pessoa marcou", async () => {
    mostrar(revisao);
    clicar("Instalar o que falta");
    igual(pedido(), { kind: "apply", overwrite: [] });
    document.querySelector("#tela input[type=checkbox]").click();
    clicar("Instalar o que falta");
    igual(pedido(), { kind: "apply", overwrite: ["git"] });
  });
  await conferir("preparar: as saídas do fim", async () => {
    mostrar(fim);
    clicar("Tentar de novo");
    igual(pedido(), { kind: "retry" });
  });

  async function fotografar(nome) {
    for (const aba of tudo("[role=tab]").length ? tudo("[role=tab]").map(({ id }) => id) : [null]) {
      if (aba) document.getElementById(aba).click();
      await dormir(250);
      // Com o computador ocupado, a transição da aba pode passar do tempo de espera
      await Promise.all(document.getAnimations().filter((uma) => uma instanceof CSSTransition).map((uma) => uma.finished));
      const pronta = new Promise((pronto) => { window.fotoPronta = pronto; });
      webkit.messageHandlers.foto.postMessage(nome + (aba ? "-" + aba.slice(4) : ""));
      await pronta;
    }
  }
  webkit.messageHandlers.resultado.postMessage(JSON.stringify(feito));
})();
