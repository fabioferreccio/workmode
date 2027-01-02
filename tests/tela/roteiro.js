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
  await conferir("os botões do topo, do rodapé e das abas pedem a coisa certa", async () => {
    mostrar({ ...detalhes, sessions: [...detalhes.sessions, { name: "zsh", detail: "terminal" }] });
    irPara("geral");
    for (const [texto, kind] of [["Atualizar", "refresh"], [">_ Terminal", "terminal"], ["Configurações", "settings"], ["⏱ " + detalhes.automation, "automation"],
      ["Pausar", "pause"], ["Desligar ambiente…", "off"], ["Liberar memória", "reclaim"]]) {
      clicar(texto);
      igual(pedido(), { kind });
    }
    clicar("Ver todas");
    exigir(!botoes("Ver todas").length, "as outras sessões não apareceram");
    clicar("Gerenciar →");
    igual(document.activeElement.id, "aba-conteineres");
    clicar("Descarregar");
    igual(pedido(), { kind: "unload", name: detalhes.models[0].name });
    clicar("Parar servidor");
    igual(pedido().kind, "unload");
    clicar("Parar servidor");
    igual(pedido(), { kind: "server", on: false });
    mostrar(desligado);
    irPara("disco");
    clicar("Compactar disco (.vhdx)");
    igual(pedido(), { kind: "compact" });
    mostrar(cenas.pausado);
    clicar("Retomar");
    igual(pedido(), { kind: "on" });
  });
  await conferir("trocar de perfil: direto com o ambiente desligado, com pergunta se estiver ligado", async () => {
    const escolher = () => {
      const lista = document.querySelector("[aria-label='Perfil em uso']");
      lista.value = detalhes.profiles[1].path;
      lista.dispatchEvent(new Event("change"));
      return lista;
    };
    mostrar(detalhes);
    const lista = escolher();
    igual(pedidos, []);
    clicar("Cancelar");
    igual([pedidos, lista.value], [[], detalhes.profiles[0].path]);
    escolher();
    clicar("Trocar perfil");
    igual(pedidos, [{ kind: "profile", path: detalhes.profiles[1].path }]);
    mostrar(desligado);
    escolher();
    igual(pedidos.length, 2);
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
  await conferir("configurações: cada escolha da automação parte do que está na tela", async () => {
    mostrar(configuracoes);
    irPara("automation");
    const marcar = (texto) => tudo("#painel-automation label").find((item) => item.textContent.includes(texto)).querySelector("input").click();
    const escolher = (texto, valor) => {
      const lista = tudo("#painel-automation label").find((item) => item.textContent.startsWith(texto)).querySelector("select");
      lista.value = valor;
      lista.dispatchEvent(new Event("change", { bubbles: true }));
    };
    const permitir = () => tudo("#painel-automation label").find((item) => item.textContent.startsWith("Permitir desligar"));
    exigir(!visivel(permitir()), "a permissão aparece só com pausa");
    escolher("Depois de", "60");
    marcar("Desligar ambiente");
    exigir(visivel(permitir()), "a permissão não aparece ao desligar");
    permitir().querySelector("input").click();
    marcar("em um horário");
    escolher("Dias", "all");
    clicar("Salvar alterações");
    const { automation } = configuracoes.saved;
    igual(pedido(), { kind: "save", draft: { automation: { ...automation, idle: { ...automation.idle, minutes: 60, act: "off" },
      daily: { ...automation.daily, on: true, days: "all" }, offWithSessions: true } } });
  });
  await conferir("configurações: Ollama e perfis levam junto o que ainda não foi salvo", async () => {
    mostrar(cenas.ollamaVoltou);
    irPara("general");
    tudo("#painel-general input[name=ollama]")[1].click();
    clicar("Desativar novamente");
    igual(pedido(), { kind: "ollama", draft: { ollama: "system" } });
    irPara("profiles");
    clicar("Ativar");
    igual(pedido(), { kind: "activate", path: configuracoes.profiles[1].path, draft: { ollama: "system" } });
    window.dispatchEvent(new Event("focus"));
    igual(pedidos.find(({ kind }) => kind === "focus"), { kind: "focus", draft: { ollama: "system" } });
  });
  await conferir("configurações: a consulta de versões só sai do botão, e o texto de fora é só texto", async () => {
    mostrar(configuracoes);
    irPara("general");
    const marca = tudo("#painel-general label").find((item) => item.textContent.startsWith("Incluir pré-lançamentos")).querySelector("input");
    marca.click();
    exigir(!pedidos.length, "marcar já consultou");
    tudo("summary").find(visivel).click();
    clicar("Verificar atualizações");
    igual(pedido(), { kind: "checkUpdate", draft: { prereleases: true } });
    mostrar(cenas.consultando);
    exigir(marca.disabled && document.body.textContent.includes("Consultando o GitHub"), "a consulta não trava a tela");
    mostrar(cenas.versaoNova);
    const resposta = document.getElementById("atualizacao");
    exigir(document.activeElement === resposta && visivel(resposta), "a resposta não recebeu o foco");
    exigir(resposta.getBoundingClientRect().top < botoes("Salvar alterações")[0].getBoundingClientRect().top, "a resposta ficou fora da vista");
    exigir(resposta.textContent.includes("<img src=x") && !resposta.querySelector("img"), "o texto de fora virou HTML");
    exigir(document.querySelector("details.mudancas").open, "as mudanças fecharam sozinhas");
    clicar("Abrir a página da versão");
    igual(pedido(), { kind: "openRelease", draft: { prereleases: true } });
  });
  await conferir("configurações: o programa leva para a automação", async () => {
    irPara("automation");
    exigir(document.getElementById("aba-automation").ariaSelected === "true", "não foi");
  });

  const { projetos, projetosSemLazygit, projetosDesligado, projetosSemPerfil } = cenas;
  const busca = () => document.querySelector("input[type=search]");
  const digitar = (texto) => { busca().value = texto; busca().dispatchEvent(new Event("input", { bubbles: true })); };
  const nomes = () => tudo("li .nome").map((item) => item.textContent);
  const filtro = (texto) => tudo("[aria-pressed]").find((item) => item.textContent.startsWith(texto));
  await conferir("projetos: um clique abre o lazygit ou o terminal na pasta certa", async () => {
    mostrar(projetos);
    igual(nomes().length, 9);
    document.querySelector('[aria-label="Abrir lazygit em trabalho/cliente-a/portal"]').click();
    igual(pedido(), { kind: "open", path: "trabalho/cliente-a/portal", tool: "lazygit" });
    document.querySelector('[aria-label="Abrir terminal em sandbox/modelo-pesado"]').click();
    igual(pedido(), { kind: "open", path: "sandbox/modelo-pesado", tool: "terminal" });
    exigir(document.querySelector('[aria-label="Abrir lazygit em sandbox/modelo-pesado"]').disabled, "o ilegível oferece o lazygit");
  });
  await conferir("projetos: busca, filtros e áreas se somam", async () => {
    tecla("/", document.body);
    exigir(document.activeElement === busca(), "a barra não levou à busca");
    digitar("COBRANCA");
    igual(nomes(), ["cliente-b/cobrança"]);
    digitar("main");
    filtro("Com alterações").click();
    igual(nomes(), ["jogo", "cliente-a/api-pagamentos"]);
    filtro("trabalho").click();
    igual(nomes(), ["cliente-a/api-pagamentos"]);
    igual(tudo("[aria-pressed=true]").map((item) => item.firstChild.textContent), ["Com alterações", "trabalho"]);
    filtro("Conflitos").click();
    digitar("nada disso");
    igual(nomes(), []);
    clicar("Limpar filtros");
    igual([nomes().length, busca().value, document.activeElement === busca()], [9, "", true]);
    igual(pedidos, []);
  });
  await conferir("projetos: ler de novo ao voltar mantém a busca, o filtro, o foco e a rolagem", async () => {
    mostrar({ ...projetos, notes: [] });
    window.dispatchEvent(new Event("focus"));
    igual(pedido(), { kind: "focus" });
    const lista = () => document.querySelector(".painel");
    lista().scrollTop = 120;
    const botao = document.querySelector('[aria-label="Abrir terminal em rascunho"]');
    botao.focus({ preventScroll: true });
    igual(lista().scrollTop, 120);
    mostrar({ ...projetos, notes: [], quiet: true });
    exigir(!botao.isConnected, "a tela não foi refeita");
    igual([document.activeElement.ariaLabel, lista().scrollTop], ["Abrir terminal em rascunho", 120]);
    filtro("Conflitos").click();
    busca().focus();
    digitar("api");
    mostrar({ ...projetos, notes: [], quiet: true });
    igual([nomes(), busca().value, document.activeElement === busca()], [["cliente-a/api-pagamentos"], "api", true]);
  });
  await conferir("projetos: Esc limpa a busca e, sem ela, fecha; F5 lê de novo", async () => {
    tecla("Escape");
    igual([busca().value, pedidos], ["", []]);
    tecla("F5");
    igual(pedido(), { kind: "refresh" });
    mostrar({ kind: "progress", text: "Lendo" });
    tecla("F5");
    tecla("Escape");
    igual(pedidos.length, 1);
    mostrar(projetos);
    tecla("Escape");
    igual(pedido(), { kind: "close" });
  });
  await conferir("projetos: nome estranho nunca vira HTML", async () => {
    const nome = "<img src=x onerror=alert(1)>; rm 'x' \"y\"";
    mostrar({ ...projetos, areas: [{ name: "a", title: nome, projects: [{ ...projetos.areas[0].projects[0], name: nome, path: nome, head: nome }] }] });
    filtro("Todos").click();
    exigir(!document.querySelector("#tela img"), "o nome virou HTML");
    clicar(">_ Terminal");
    igual(pedido(), { kind: "open", path: nome, tool: "terminal" });
  });
  await conferir("projetos: sem lazygit, só ele fica desabilitado", async () => {
    mostrar(projetosSemLazygit);
    exigir(botoes("lazygit").length === 9 && botoes("lazygit").every((item) => item.disabled && item.title), "o lazygit ainda abre");
    exigir(botoes(">_ Terminal").every((item) => !item.disabled), "o terminal não abre");
  });
  await conferir("projetos: desligado oferece ligar; sem perfil, preparar", async () => {
    mostrar(projetosDesligado);
    igual(pedidos, []);
    clicar("Ligar ambiente");
    igual(pedido(), { kind: "on" });
    mostrar(projetosSemPerfil);
    clicar("Preparar este computador");
    igual(pedido(), { kind: "prepare" });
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
  await conferir("preparar: trocar o tipo da conta leva só o que a pessoa mudou", async () => {
    mostrar({ ...formulario, answers: {} });
    document.getElementById("memoria").value = "6";
    tudo("#tela input[type=radio]")[1].click();
    igual(pedidos, [{ kind: "mode", secondary: true, answers: { memoria: "6" } }]);
    clicar("Voltar");
    igual(pedido(), { kind: "back" });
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
