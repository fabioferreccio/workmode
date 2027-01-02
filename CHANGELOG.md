# Mudanças

Formato [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e versões [SemVer 2.0.0](https://semver.org/lang/pt-BR/).
Como lançar: [versionamento](docs/guias/versionamento.md).

## [Unreleased]

## [0.7.0] - 2027-01-02

Acompanhamento dos seus projetos Git sem sair do Workmode e verificação de novas versões sob demanda, no Windows 11 e no Ubuntu 24.04/26.04: janela **Projetos** e comandos de CLI (`workmode projects`, `lazygit` e `terminal`) em modo somente leitura e sem rede, além de **Verificar atualizações** em **Configurações → Geral** e `workmode check-update`.

**Versão de pré-lançamento (Pre-release).** Esta versão é publicada como pré-lançamento; a marcação como versão estável (**Latest**) depende da conclusão das provas em uso real. Foi testada com testes automatizados, com as janelas percorridas em tela virtual no Linux (WebKit real e Docker, Ollama e placa de vídeo simulados), leitura real de repositórios Git sem alterá-los e ensaios em Windows descartável do GitHub (abertura das quatro janelas, compactação de disco virtual, encerramento de programa, controle do Ollama e atualização pelas telas do instalador). Ainda **não** foram provados em uso real: em um Windows 11 em uso, distro WSL real, o aplicativo do Ollama de verdade, abrir o Terminal do Windows e o `lazygit` de verdade, a memória de vídeo devolvida, o início automático ao reiniciar depois de atualizar, um dia inteiro de automação e a barra de tarefas com o programa fixado; no Linux, um GNOME real.

**Para quem atualiza:** no Windows, confira **Configurações → Geral → Abrir com o Windows**. Se uma atualização anterior o desativou, ative-o uma vez; a partir desta versão ele é mantido.

**Limites conhecidos:**
- A janela **Projetos** e `workmode projects` são somente leitura, nunca usam a rede e não ligam o ambiente sozinhos (com o ambiente desligado, oferecem ligar). Como a leitura usa o `git status`, filtros configurados no próprio repositório podem ser executados — mantenha em `~/projetos` apenas repositórios em que você confia.
- **Verificar atualizações** faz a primeira consulta do Workmode à internet, mas apenas quando você clica ou executa `workmode check-update` (nunca em segundo plano). Usa o `curl` do sistema (recomendado no pacote `.deb` do Ubuntu), não envia dados do perfil ou do computador e não baixa nem instala nada. A opção "Incluir pré-lançamentos" começa desligada, mas a tela avisa quando existe um pré-lançamento mais novo.
- Os arquivos não têm assinatura paga: o Windows avisa que não reconhece o aplicativo. Siga o [guia para baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.7.0/docs/guias/baixar-e-conferir.md) antes de abrir.
- No Windows, as janelas usam o WebView2, que já vem com o Windows 11; se faltar, a CLI (`workmode`) faz tudo pelo terminal.
- No GNOME, o ícone da bandeja depende da extensão AppIndicator ("Ubuntu AppIndicators"). Sem ela, a bandeja explica o que fazer, mostra o estado e fecha; a CLI continua completa.
- Não há atualização automática nem versão para macOS.

### Adicionado
- **CLI (`workmode projects`, `lazygit` e `terminal`):** lista os repositórios Git de `~/projetos`, com a branch, o que mudou e os conflitos de cada um, e abre o `lazygit` ou um terminal na pasta do projeto. Só leitura e sem usar a rede ([referência](https://github.com/fabioferreccio/workmode/blob/v0.7.0/docs/referencia/cli.md#os-projetos)).
- **Janela "Projetos":** no menu do ícone, mostra os repositórios Git por área, com busca e filtros, e abre o `lazygit` ou um terminal na pasta certa em um clique. Com o ambiente desligado, não o liga: oferece ligar ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.7.0/docs/guias/usar-a-bandeja.md#a-janela-de-projetos)).
- **Verificar atualizações:** em **Configurações → Geral** ou com `workmode check-update`, mostra o que mudou na sua versão (sem internet) e consulta o GitHub se há uma mais nova apenas quando você pede, sem baixar nem instalar nada ([referência](https://github.com/fabioferreccio/workmode/blob/v0.7.0/docs/referencia/cli.md#verificar-atualizações)).

### Alterado
- **Setup do Windows:** avisa quando um campo do perfil está com outra caixa (`Email` no lugar de `email`) e diz o nome certo. O perfil continua aceito ali; o setup do Linux e o Workmode já o recusavam.

### Corrigido
- **Windows:** um `lazygit` ou `lazydocker` aberto direto, sem um shell, não contava como sessão aberta. Com a automação em "desligar", o ambiente podia ser desligado com ele em uso. Agora ele aparece na lista e, sem a sua permissão, o ambiente só é pausado.
- **Windows:** atualizar com a opção "Desinstalar antes de instalar" desativava o **Abrir com o Windows**, e o Workmode não abria mais com o computador. Agora o instalador o mantém como estava.

## [0.6.0] - 2027-01-01

Controle mais fino do ambiente, no Windows 11 e no Ubuntu 24.04/26.04: janela **Detalhes** em quatro abas com atualização ao vivo e memória de vídeo (NVIDIA), ações em um item por vez (`stop`, `unload` e `end`), compactação do disco virtual do WSL (`compact`), controle opcional do servidor do Ollama, automação por ociosidade ou horário, troca rápida de perfil e atalho para abrir o terminal nos projetos.

**Versão de pré-lançamento.** Foi testada com testes automatizados, com o programa em execução no Linux em tela virtual (com Docker, Ollama e placa de vídeo simulados) e em Windows descartável do GitHub: compactar um disco virtual de verdade (420 MB para 132 MB, com arquivos intactos), encerrar um programa de verdade, tirar e devolver o início automático com atalho e registro de verdade, parar só os processos da pasta do Ollama e disparar o aviso de atualização de ícones. Ainda **não** foram provados em uso real: em um Windows 11 em uso, compactar o disco de uma distro real, o aplicativo do Ollama de verdade, abrir o Terminal do Windows, a memória de vídeo que volta, um dia inteiro de automação, as janelas novas e a barra de tarefas com o programa fixado; no Linux, um GNOME real.

**Para quem atualiza:** a v0.5.1 não existe — a correção dos ícones do Windows sai nesta versão. Quem instalou a v0.5.0 ou anterior vê o ícone certo ao instalar a v0.6.0 por cima (a barra de tarefas com o programa fixado ainda não foi provada). Se você ativar o controle do Ollama pelo Workmode e depois decidir remover o Workmode, volte o Ollama antes para **Iniciar com o sistema** (ou `workmode ollama system`) para recuperar o início automático.

**Limites conhecidos:**
- A automação vem desligada e, por padrão, só pausa (sem fechar nada). O servidor do Ollama fica como está até você escolher.
- Compactar o disco virtual do WSL só funciona com o ambiente desligado e não apaga nenhum arquivo.
- Encerrar (`end`) só atinge programas da própria conta, nunca partes do sistema, Docker, WSL, Ollama ou terminais.
- Os arquivos não têm assinatura paga: o Windows avisa que não reconhece o aplicativo. Siga o [guia para baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/guias/baixar-e-conferir.md) antes de abrir.
- No Windows, as janelas usam o WebView2, que já vem com o Windows 11; se faltar, a CLI (`workmode`) faz tudo pelo terminal.
- No GNOME, o ícone da bandeja depende da extensão AppIndicator ("Ubuntu AppIndicators"). Sem ela, a bandeja explica o que fazer, mostra o estado e fecha; a CLI continua completa.
- Não há atualização automática nem versão para macOS.

### Adicionado
- **CLI (`workmode status`):** mostra a memória de vídeo das placas NVIDIA (em uso e total) e quanto volta ao descarregar os modelos do Ollama; `pause`, `off` e `reclaim` dizem quanto dela voltou ([referência](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/referencia/cli.md#o-que-o-status-consulta)).
- **CLI (`workmode stop`, `unload` e `end`):** param um contêiner, descarregam um modelo do Ollama ou encerram um programa da sua conta, um de cada vez; parar e encerrar perguntam antes, e partes do sistema nunca são encerradas ([referência](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/referencia/cli.md#o-que-o-end-pode-encerrar)).
- **CLI (`workmode compact`):** com o ambiente desligado, diminui o disco virtual do WSL (`.vhdx`) e mostra quanto voltou ao Windows, sem apagar nada e sem pedir administrador; o `status` mostra o tamanho atual ([referência](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/referencia/cli.md#o-que-o-compact-faz)).
- **Agir sozinho (`workmode automation`):** a bandeja pode pausar o ambiente depois de um tempo sem uso ou em um horário; vem desligado e, por padrão, só pausa, e desligar sozinho só acontece sem sessões abertas, a menos que você permita ([referência](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/referencia/cli.md#agir-sozinho)).
- **Janela "Detalhes":** permite parar um contêiner, descarregar um modelo, encerrar um programa da sua conta e compactar o disco do WSL; parar e encerrar perguntam na própria linha ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/guias/usar-a-bandeja.md#a-janela-de-detalhes)).
- **Troca rápida de perfil:** no topo de Detalhes ou em **Configurações → Perfis**, com um clique; trocar não liga nem desliga nada, e a janela diz o que muda ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/guias/usar-a-bandeja.md#as-configurações)).
- **Servidor do Ollama:** dá para ligar e parar em Detalhes ou com `workmode ollama start` e `stop`, sem mexer no resto; em **Configurações → Geral**, você escolhe se ele inicia com o sistema (padrão) ou se o Workmode o liga e desliga com o ambiente ([referência](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/referencia/cli.md#o-servidor-do-ollama)).
- **Abrir terminal nos projetos:** no menu do ícone e em Detalhes, abre o seu terminal já na pasta dos projetos e nunca liga o ambiente ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/guias/usar-a-bandeja.md)).
- **Detalhes ao vivo:** a janela se atualiza sozinha enquanto está aberta, sem perder a aba, a rolagem nem o que você ia clicar ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.6.0/docs/guias/usar-a-bandeja.md#a-janela-de-detalhes)).

### Alterado
- **Janela "Detalhes":** maior e organizada em quatro abas, com três medidores sempre à vista (memória da VM, memória livre e memória de vídeo); maximizada, o conteúdo fica no centro.
- **Janela "Configurações":** organizada em três abas: Geral, Automação e Perfis.

### Corrigido
- **Windows:** ao instalar por cima de uma versão anterior, o atalho da Área de Trabalho e a barra de tarefas podiam manter o ícone antigo até o Windows reiniciar; agora o instalador avisa o Windows para refazer os ícones.
- **Windows:** o desinstalador passa a usar o ícone do Workmode.

## [0.5.0] - 2027-01-01

Mostra quem mais ocupa memória, no ambiente e no resto do computador, e traz o **Liberar memória** (`workmode reclaim` e um botão na janela **Detalhes**), que recupera uma parte sem fechar nenhum programa, no Windows 11 e no Ubuntu 24.04/26.04.

**Versão de pré-lançamento.** Foi testada com testes automatizados, com a janela em execução no Linux, em tela virtual e com um Docker simulado, com a consulta dos aplicativos, só para leitura, em um Windows 11 real e, em máquinas descartáveis do GitHub, liberando o cache de verdade no Linux com um contêiner de pé e enxugando um programa de verdade no Windows sem fechá-lo. Ainda **não** foram provados em uso real: quanta memória a VM do WSL devolve, a janela nova em um Windows em uso ou em um GNOME real, a memória recuperada ao desligar, a permissão de administrador e o reinício com retomada.

**O que volta de fato ao liberar:** os modelos do Ollama e, no WSL, o cache do Linux voltam a ser memória livre. Enxugar os aplicativos do Windows só leva as páginas paradas para a espera ou para o arquivo de paginação: elas voltam quando o aplicativo as usa, o que pode deixá-lo mais lento por um instante. No Linux nativo, o cache já conta como memória disponível, e o número quase não muda.

**Limites conhecidos:**
- Os arquivos não têm assinatura paga: o Windows avisa que não reconhece o aplicativo. Siga o [guia para baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.5.0/docs/guias/baixar-e-conferir.md) antes de abrir.
- No Windows, as janelas usam o WebView2, que já vem com o Windows 11. Se faltar, a CLI `workmode` prepara, mostra o estado, liga, pausa, desliga e libera memória pelo terminal.
- No GNOME, o ícone da bandeja depende da extensão AppIndicator ("Ubuntu AppIndicators"). Sem ela, a bandeja explica o que fazer, mostra o estado e fecha; a CLI continua completa.
- Não há atualização automática nem versão para macOS.

### Adicionado
- **Janela "Detalhes":** o cartão **Maior consumo de memória** mostra os 5 que mais ocupam no ambiente e os 5 do resto do computador, só com nome e tamanho, e o botão **Liberar memória** recupera uma parte sem fechar nada e mostra a memória antes e depois ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.5.0/docs/guias/usar-a-bandeja.md#a-janela-de-detalhes)).
- **CLI (`workmode reclaim`):** libera memória sem fechar nada: descarrega os modelos do Ollama, libera o cache do Linux e enxuga os aplicativos da sua conta do Windows. No Windows, as páginas dos aplicativos voltam quando eles as usam; no Linux nativo, o cache só é liberado se a conta puder usar o `sudo` sem senha ([referência](https://github.com/fabioferreccio/workmode/blob/v0.5.0/docs/referencia/cli.md#o-que-o-reclaim-faz)).
- **CLI (`workmode status`):** mostra os 5 maiores consumos de memória no ambiente e os 5 do resto do computador, só com nome e tamanho, e quanto do cache do Linux pode ser liberado ([referência](https://github.com/fabioferreccio/workmode/blob/v0.5.0/docs/referencia/cli.md#o-que-o-status-consulta)).

### Alterado
- **Janela "Detalhes":** o botão "Abrir configurações" passa a se chamar "Configurações", como no menu.

## [0.4.0] - 2027-01-01

Nova cara da bandeja e duas janelas sob demanda, **Detalhes** e **Configurações**, para ver o que está rodando, ligar ou desligar por lá, trocar de perfil e escolher se o ambiente liga sozinho ao entrar na conta, no Windows 11 e no Ubuntu 24.04/26.04.

**Versão de pré-lançamento.** Foi testada com testes automatizados, com o programa em execução no Linux, em tela virtual e com um Docker simulado (menu em cada estado, as três janelas pelo teclado, desligar com confirmação, salvar, abertura automática ligando o ambiente e nenhum processo sobrando ao fechar), e instalando, abrindo e fechando as três janelas em um Windows descartável do GitHub. Ainda **não** foram provados em uso real: Windows 11 com WSL de verdade, GNOME real, a memória recuperada ao desligar, a permissão de administrador e o reinício com retomada.

**Para quem atualiza:** quem já usava "Abrir com o Windows" continua com ele ativo. Ao salvar qualquer mudança em **Configurações…**, o Workmode refaz essa entrada, e é isso que permite usar a opção **Ligar sozinho**.

**Limites conhecidos:**
- Os arquivos não têm assinatura paga: o Windows avisa que não reconhece o aplicativo. Siga o [guia para baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.4.0/docs/guias/baixar-e-conferir.md) antes de abrir.
- No Windows, as três janelas usam o WebView2, que já vem com o Windows 11. Se faltar, a CLI `workmode` prepara, mostra o estado, liga, pausa e desliga pelo terminal.
- No Linux nativo, a preparação só confere Docker, Ollama e a extensão do GNOME, sem instalar nada nem pedir senha. A janela **Detalhes** não lista sessões, porque o "Desligar" não as encerra.
- No GNOME, o ícone da bandeja depende da extensão AppIndicator ("Ubuntu AppIndicators"). Sem ela, a bandeja explica o que fazer, mostra o estado e fecha; a CLI continua completa.
- Não há atualização automática nem versão para macOS.

### Adicionado
- **Janela "Detalhes":** no lugar do aviso de texto, "Ver detalhes…" abre uma janela com o estado, a memória usada e a livre, os contêineres, as sessões e agentes abertos e os modelos do Ollama, com o tamanho de cada um. Dali também dá para ligar, pausar e desligar, com a mesma confirmação de sempre, ou ligar só o que falta. Ao fechar, não fica nada na memória ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.4.0/docs/guias/usar-a-bandeja.md#a-janela-de-detalhes)).
- **Janela "Configurações":** reúne "Abrir com o Windows", a troca de perfil e a criação de outro, e traz a opção **Ao iniciar o computador**, para escolher entre começar desligado, o padrão, ou ligar o ambiente sozinho ao entrar na conta ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.4.0/docs/guias/usar-a-bandeja.md#as-configurações)).
- **CLI:** `usage` no `--json` traz `totalMb`, a memória total do computador.

### Alterado
- **Menu da bandeja mais enxuto:** mostra só as ações que cabem no estado atual. Ligado, some "Ligar ambiente"; desligado, somem "Pausar" e "Desligar ambiente…"; pausado, some "Pausar". "Trocar perfil…" e "Abrir com o Windows" foram para **Configurações…**.
- **Ligado ou pausado:** a bandeja distingue os dois sem depender de uma ação sua, mesmo com o Ubuntu aberto só por um terminal.
- **Nova identidade visual:** o ícone da bandeja muda de cor e de desenho conforme o estado (ligado, pausado, desligado ou com problema), e o aplicativo, o instalador e o atalho ganham a nova logo.
- **Janela "Preparar este computador" redesenhada:** mostra em que etapa você está, separa o que será instalado do que já está certo e acompanha o tema claro ou escuro do sistema.
- **Avisos mais claros:** um ambiente pela metade agora diz "ligar o ambiente resolve", em vez de citar o comando da CLI.

### Corrigido
- Desinstalar no Windows apaga também os arquivos que o WebView2 guardava para desenhar as janelas.

## [0.3.1] - 2027-01-01

Correção na preparação do computador no Windows: agora cada pendência dentro do Ubuntu aparece na lista com o motivo, em vez de só avisar que "há pendências no WSL".

**Versão de pré-lançamento.** Esta correção foi testada só com testes automatizados no Linux e no Windows do GitHub, com o WSL simulado — ainda **não** foi provada em um Windows 11 com WSL de verdade (onde o defeito foi encontrado). Os demais limites continuam os da v0.3.0, listados no [CHANGELOG](https://github.com/fabioferreccio/workmode/blob/v0.3.1/CHANGELOG.md#030---2027-01-01).

### Corrigido
- **Pendências do Ubuntu na preparação:** a janela e o `workmode setup` agora listam cada item que falta ou difere dentro do Ubuntu, com o motivo (por exemplo, `Ubuntu: Nome e e-mail do Git: diferente do perfil: user.name` ou `Ubuntu: Acesso ao Ollama: faltam modelos: bge-m3`), em vez de mostrar apenas "Programas dentro do Ubuntu: há pendências no WSL". O `setup.ps1` rodado à mão também lista cada pendência.
- Manter uma diferença do Ubuntu como está não faz mais a preparação abrir o terminal para perguntar de novo.
- O motivo de uma pendência não expõe mais o caminho da pasta pessoal (que traz o nome do usuário do Ubuntu).

## [0.3.0] - 2027-01-01

Preparação guiada do computador pela janela da bandeja ou pelo terminal (`workmode init` e `workmode setup`), sem precisar editar JSON nem rodar o `setup.ps1` à mão, além de tudo o que veio na v0.2.0 para ligar, pausar e desligar o ambiente no Windows 11 e no Ubuntu 24.04/26.04.

**Versão de pré-lançamento.** Foi testada com simulação completa (`workmode setup --dry-run`, PowerShell 5.1 e `setup.ps1` reais, sem administrador, mais agendar e cancelar a retomada no registro) em um Windows descartável do GitHub, com `init`, `setup` e `off` com Docker real no Linux do GitHub, e abrindo e fechando a janela nos dois sistemas (fechada, não deixa processo nem memória). No Linux, em tela virtual, ela também criou um perfil e mostrou a lista. Ainda **não** foram provados em máquina real: instalar de verdade no Windows pela preparação, a permissão de administrador, o reinício com retomada, criar o usuário do Ubuntu, abrir a janela em um Windows em uso ou em um GNOME real, nem a memória recuperada ao desligar. Use em uma máquina de teste e comece com `workmode init` e `workmode setup --dry-run`, que só cria o perfil e mostra o que falta.

**Limites conhecidos:**
- Os arquivos não têm assinatura paga: o Windows avisa que não reconhece o aplicativo. Siga o [guia para baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.3.0/docs/guias/baixar-e-conferir.md) antes de abrir.
- No Linux nativo, a preparação só confere Docker, Ollama e a extensão do GNOME: não instala nada nem pede senha de administrador.
- No Windows, a janela de preparação usa o WebView2, que já vem com o Windows 11. Se faltar, `workmode setup` no terminal faz o mesmo.
- As senhas (usuário do Ubuntu, chave SSH e conta secundária) são digitadas em uma janela de terminal, nunca na janela da preparação.
- No GNOME, o ícone da bandeja depende da extensão AppIndicator ("Ubuntu AppIndicators"). Sem ela, a bandeja explica o que fazer, mostra o estado e fecha; a CLI continua completa.
- Não há atualização automática nem versão para macOS.

### Adicionado
- **`workmode init`:** cria o perfil por perguntas ou por opções, sem editar JSON, e confere o conteúdo antes de gravar ([usar a CLI](https://github.com/fabioferreccio/workmode/blob/v0.3.0/docs/guias/usar-a-cli.md#2-criar-o-perfil-e-preparar-o-computador)).
- **`workmode setup`:** mostra o que está certo, o que falta e o que difere do perfil, pede confirmação, instala no Windows e liga o ambiente. Pede administrador só na etapa da máquina e agenda a retomada após reiniciar; desistir ou falhar não deixa nada agendado. No Linux nativo, só confere Docker, Ollama e a extensão do GNOME ([instalar](https://github.com/fabioferreccio/workmode/blob/v0.3.0/docs/guias/instalar.md#o-caminho-curto)).
- **"Preparar este computador…" na bandeja:** o mesmo fluxo em uma janela sob demanda, com formulário e lista do que falta. Abre também no primeiro uso e roda em um processo à parte, que sai da memória ao fechar ([usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.3.0/docs/guias/usar-a-bandeja.md#3-preparar-o-computador)).
- O `.zip` do Windows passa a trazer a pasta `setup`, usada pelo `workmode setup`.

### Alterado
- No primeiro uso, a bandeja abre a janela de preparação em vez do seletor de arquivo. Quem já tem um perfil pode escolhê-lo nela.

## [0.2.0] - 2027-01-01

Primeira versão do Workmode com programas para baixar: liga, pausa e desliga seu ambiente de desenvolvimento e IA (WSL, Docker, serviços e Ollama) pela bandeja do sistema ou pela linha de comando, no Windows 11 e no Ubuntu 24.04/26.04.

**Versão de pré-lançamento.** Foi testada apenas com simulações, em contêineres e em máquinas descartáveis do GitHub. Ainda **não** foi provada em uso real no Windows 11 com WSL nem no Ubuntu com GNOME. Quanto de memória volta ao desligar ainda não foi medido. Antes de usar em uma máquina importante, salve seu trabalho e comece com `workmode off --dry-run`, que só mostra o que seria fechado.

**Limites conhecidos:**
- Os arquivos não têm assinatura paga: o Windows avisa que não reconhece o aplicativo. Siga o [guia para baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.2.0/docs/guias/baixar-e-conferir.md) (soma SHA-256 e atestado do GitHub) antes de abrir.
- No GNOME, o ícone depende da extensão AppIndicator ("Ubuntu AppIndicators"). Sem ela, a bandeja explica o que fazer, mostra o estado e fecha; a CLI continua completa.
- No Ubuntu, o pacote não instala Docker nem Ollama e não coloca sua conta no grupo `docker`.
- Não há atualização automática nem versão para macOS.

### Adicionado
- **Ligar, pausar e desligar pela CLI (`workmode`).** `on` liga a distro no Windows (mantendo-a ligada mesmo sem terminal aberto) e sobe os serviços do perfil. `pause` para os contêineres sem forçar e descarrega os modelos do Ollama. `off` faz o mesmo, lista o que será fechado, pede confirmação, encerra só a distro do perfil no Windows e mostra a variação da memória disponível.
- **Estado do ambiente.** `status` mostra memória, contêineres, modelos do Ollama e — no Windows, sem ligar a VM — distro, agentes, editores e terminais, além de explicar quando o ambiente ficou pela metade e o que fazer. Todos os comandos aceitam `--json`; `on`, `pause` e `off` aceitam `--dry-run`.
- **Bandeja** no Windows e no Linux, com as mesmas ações, estado e memória no menu e confirmação obrigatória ao desligar. Pode abrir ao entrar na conta (só na sua conta; vem desmarcado).
- **Instalador do Windows**, por conta e sem administrador, reunindo a bandeja, a CLI e o setup que já existia na v0.1.0. Há também um `.zip` só com a CLI.
- **Pacote `.deb`** para o Ubuntu 24.04 e 26.04 de 64 bits instalado direto na máquina, com a bandeja, a CLI e o atalho no menu de aplicativos. Não cria serviço, conta nem grupo.
- **Linux nativo.** Controla só os serviços do perfil e os modelos do Ollama. O `off` nunca desliga o computador nem encerra terminal, editor, agente ou o serviço do Docker. Dentro do WSL, tanto a CLI quanto a bandeja recusam rodar e apontam o Windows.
- **Proteção contra concorrência:** `on`, `pause` e `off` se recusam a começar enquanto outra operação do Workmode estiver em andamento.
- **Novos campos opcionais no perfil:** `lifecycle` (arquivos do Docker Compose a subir e prazo para parar contêineres) e `lifecycle.userServices` (só no Linux nativo: serviços `systemd` da própria conta que o `on` liga, o `pause` não mexe e o `off` para). Perfis antigos continuam válidos.
- **Documentação e provas:** guias para [baixar e conferir](https://github.com/fabioferreccio/workmode/blob/v0.2.0/docs/guias/baixar-e-conferir.md), [usar a bandeja](https://github.com/fabioferreccio/workmode/blob/v0.2.0/docs/guias/usar-a-bandeja.md) e [usar a CLI](https://github.com/fabioferreccio/workmode/blob/v0.2.0/docs/guias/usar-a-cli.md), com solução de problemas, além de guia e scripts da Fase 0 para provas em uma VM temporária do Hyper-V.

### Alterado
- O código passa a ter licença MIT.
- A seção `wsl` do perfil passa a ser opcional, para o Linux nativo. No Windows ela continua obrigatória.
- A descrição do produto no README deixou de prometer escolha entre "modo nativo ou isolado".

### Corrigido
- O setup no Windows agora verifica e ativa o recurso `VirtualMachinePlatform` na etapa de administrador. Antes, instalar a distro em uma conta secundária podia falhar por falta de permissão.

## [0.1.0] - 2026-12-27

Primeira versão do Workmode: scripts para instalar e conferir um ambiente de desenvolvimento e IA no Windows 11 com WSL2.

Esta versão traz **só o código-fonte do setup** — ainda não há executável nem instalador para baixar, e ainda não liga nem desliga o ambiente. A parte Windows foi testada só com simulações. Como usar: [guia de instalação](https://github.com/fabioferreccio/workmode/blob/v0.1.0/docs/guias/instalar.md).

### Adicionado
- Instalação e conferência do ambiente no Windows 11 com WSL2: Docker com GPU, Ollama, Maestri, agentes de IA, Git e `rag-local`.
- Modos de conferir, simular e aplicar, com backup e sem mudanças na segunda execução.
- Perfil em JSON validado, com conta principal e conta secundária.
- Guias, arquitetura, decisões 0001 a 0010 e planos das Fases 0 e 2.
- Fluxo de trabalho no Git, matriz de versão e conferência automática de versão, histórico e links.

### Alterado
- O projeto passa a se chamar Workmode. Os identificadores `setup-dev-ia` continuam os mesmos.
- Em relação ao `automacao-setup-dev-ia`, o código foi para `components/` e o esquema do perfil para `schema/`.
