# Arquitetura da bandeja

> Desenho das Fases [3](../planos/fase-3-bandeja.md) e [5](../planos/fase-5-linux.md), em implementação e **sem prova em um Windows nem
> em um GNOME real**. Parte das decisões [0004](../decisoes/0004-tauri-e-rust.md), [0011](../decisoes/0011-bandeja-sem-janela.md),
> [0014](../decisoes/0014-validacao-real-em-bloco.md) e [0015](../decisoes/0015-perfil-e-desligar-no-linux.md).

## Ideia central
A bandeja é **outra porta para o mesmo ciclo da CLI**. Ela mostra, pergunta e avisa. Quem decide o que fazer, em que ordem e o
que recusar é o `core/`. Se a bandeja precisar de uma regra, a regra entra no `core/` e a CLI a ganha junto.

```
 cli/  argumentos, texto, JSON        app/  ícone, menu, diálogos, avisos (Tauri 2)
   └──────────────┬────────────────────┘
                  ├──► core/      perfil, estado, plano, ciclo e textos. Não toca no sistema
                  └──► platform/  implementa Platform: wsl.exe, PowerShell, Docker, Ollama e trava
```

As setas só descem: `app/` e `cli/` não se conhecem, e `core/` não conhece ninguém.

## Quem faz o quê

| Parte | Faz | Não faz |
|---|---|---|
| `core/` | Validar perfil, montar plano, recusar, conferir se algo mudou, percorrer as ações, escrever os textos do inventário, do plano e das observações | Rodar programa, abrir janela, conhecer Tauri |
| `platform/` (novo) | Consultar, medir e executar uma ação; impedir duas operações ao mesmo tempo | Decidir ordem ou pedir confirmação |
| `cli/` | Argumentos, pergunta no terminal, JSON, código de saída | Regra |
| `app/` (novo) | Ícone, menu, diálogo, aviso, lembrar o perfil, abrir com o Windows | Regra, `wsl.exe`, texto próprio sobre o que será encerrado |

### O que saiu da CLI antes da bandeja
Parte do que a bandeja precisa estava dentro da `cli/`. Copiar criaria duas versões das proteções do `off`.

| Onde estava | Onde está | Motivo |
|---|---|---|
| `cli/src/windows.rs` e `system.rs` | `platform/` | As duas portas falam com o mesmo WSL |
| `execute` em `cli/src/app.rs`: consultar, planejar, confirmar, consultar de novo, executar, medir | `core/`, como **ciclo** | É onde está a regra 8 do `off`: se algo mudou, não faz nada |
| `show_inventory` e `show_plan` em `cli/src/app.rs` | `core/`, devolvendo texto | O aviso do `off` precisa ser igual nos dois |

O ciclo fica em dois passos, porque o diálogo da bandeja pode ficar aberto por minutos:

```
preparar(comando)            → plano + retrato do ambiente, ou recusa, ou "nada a fazer"
confirmar(preparado, avisar) → consulta de novo; se mudou, para; senão executa e chama avisar(etapa)
```

A CLI passa a usar esses dois passos, sem mudar a saída, o JSON nem os códigos.

### Por que não chamar o `workmode.exe`
Seria a menor mudança, mas perde proteção: sem terminal, a única forma de confirmar é `--yes`, que não confere se o ambiente
mudou durante a pergunta. Também obrigaria a manter dois executáveis na mesma versão e a interpretar JSON para mostrar o
andamento.

## Menu

```
 Ligado · VM 2,2 GB · livres 9,8 GB       só leitura
 Atenção: …                               só quando o core tem observação
 ─────────
 Pausar                                   só as ações que cabem no estado
 Desligar ambiente…
 ─────────
 Abrir terminal nos projetos              nunca liga a distro
 Projetos…                                abre a janela de projetos
 Ver detalhes…                            abre a janela de detalhes
 Configurações…                           abre a janela de configurações
 Preparar este computador…                abre a janela de preparação
 ─────────
 Sair (o ambiente continua como está)
```

- **Só aparece o que cabe no estado:** ligado, "Pausar" e "Desligar ambiente…"; pausado, "Ligar ambiente" e "Desligar ambiente…";
  desligado, "Ligar ambiente". A regra é `State::offers`, no `core/`, e a janela de detalhes usa a mesma.
- **Se a consulta falhar, as três aparecem:** sem saber o estado, nenhuma pode sumir, e quem recusa o que não cabe é o `core/`.
- **Durante uma operação**, tudo fica desabilitado, inclusive o Sair, e a primeira linha mostra a etapa.
- **O `off` sempre pergunta**, com o mesmo texto da CLI e os botões `Desligar` e `Cancelar`. Não existe "não perguntar mais".
- **O botão inicial é `Cancelar`**: Enter, Esc e fechar o diálogo não desligam nada.
- **Fim ou falha** aparece em um diálogo, com o texto do `core/`.

## Atualizar sem atrapalhar
Consultar contêineres e sessões exige entrar na distro, e entrar reinicia a contagem de ociosidade. Uma bandeja consultando em
laço manteria ligada, para sempre, uma distro que ia parar sozinha.

| Consulta | O que lê | Quando |
|---|---|---|
| **Leve** | Distros ligadas e memória, só pelo Windows | A cada 60 s. Repete o estado e os avisos da última completa |
| **Completa** | A leve, mais contêineres, sessões e modelos | Ao preparar uma ação, na janela de detalhes ou no lugar da leve, se a última completa mostrou que o Workmode já mantém a distro ligada. Com a distro ligada por outro motivo, uma vez ao vê-la e depois a cada 10 minutos |

Quem escolhe entre as duas é uma função do `core/`, com teste. Uma distro sem uso para em
menos de um minuto, então entrar a cada 10 não a mantém ligada. Não há consultas durante uma operação da bandeja nem duas ao mesmo tempo. Se a operação for da CLI, a bandeja só faz a
leve: entrar na distro enquanto ela é encerrada poderia ligá-la de novo.

## Processo e threads
- **Uma bandeja por conta**, com o plugin de instância única.
- **Uma operação por vez, entre bandeja e CLI:** trava em arquivo na pasta de dados da conta, com `File::try_lock`. O sistema a
  solta se o programa cair, então não sobra trava velha.
- **Nada demorado na thread do menu.** O ciclo roda em outra thread e só devolve o andamento.
- **Sem janela preta piscando:** em um programa sem console, cada `wsl.exe` ou `powershell.exe` abriria uma. O `platform/` passa
  a usar `CREATE_NO_WINDOW`.
- **Sair não desliga nada.** A sessão que mantém a distro ligada é um processo à parte, aberto pelo `on`.
- **Aberta de dentro do Ubuntu**, a bandeja também é reconhecida e o `off` se recusa, como na CLI.

## Quando algo muda por fora

| Situação | O que acontece |
|---|---|
| O computador suspende e volta | A próxima atualização, em até 60 s, corrige o menu. Se o WSL ainda não respondeu, a falha aparece no menu e some sozinha |
| O Explorer reinicia | A biblioteca do ícone o registra de novo, com o mesmo menu |
| O perfil é apagado ou fica inválido | As ações param e o motivo aparece no menu. Se o arquivo voltar, a bandeja volta sozinha |
| "Abrir com o Windows" | Fica em "Configurações…" e grava só em `HKCU\...\Run`, com `--ao-entrar`: é assim que a bandeja sabe que foi o sistema que a abriu. Usa a biblioteca `auto-launch` direto: o plugin do Tauri, se aberto como administrador, gravaria para todas as contas |

## Dados e permissões
- Roda como usuário comum, sem porta de rede, sem serviço e sem telemetria. Só acessa a internet quando a pessoa clica em **Verificar
  atualizações** ([decisão 0030](../decisoes/0030-verificar-atualizacao.md)).
- **Primeiro uso:** sem perfil salvo, a bandeja abre a janela de preparação. Se a pessoa fechá-la, o ícone fica, a primeira linha diz
  "Escolha um perfil", e só "Preparar este computador…", "Configurações…" e "Sair" ficam ativos. O mesmo vale para perfil apagado
  ou inválido.
- Guarda, na pasta de configuração da conta, o caminho do perfil, os cinco últimos usados, se liga ao iniciar e se conta os pré-lançamentos. O perfil é relido a cada operação.
- Sem log. Se um dia houver, vale a regra atual: sem nome, e-mail, caminho ou argumento.
- A bandeja não tem página web. As que existem são as das [janelas](#as-janelas), cada uma em outro processo.

## As janelas
[Decisão 0019](../decisoes/0019-janelas-de-detalhes-e-configuracoes.md). Cada uma é o mesmo executável com um argumento, tem identificador próprio e
termina inteira ao fechar.

```
 menu ──► workmode-bandeja --detalhes ──► details.rs ──► operation.rs ──► ciclo do core ──► platform/
   │            pane.rs: mostrar, esperar, perceber que fechou                ▲
   └───────────────────────── a mesma operation.rs ───────────────────────────┘
```

| Assunto | Como é |
|---|---|
| **Uma operação, duas portas** | `operation.rs` pergunta e executa, para o menu e para a janela. Só muda quem mostra a pergunta |
| **Atualizar sozinha** | Com a janela de detalhes aberta, uma consulta leve 5 s depois da anterior, sem mexer no foco nem na rolagem. Não entra em uma distro que ia parar sozinha nem com outra operação em andamento ([decisão 0025](../decisoes/0025-detalhes-ao-vivo.md)) |
| **Projetos** | `projects.rs`. Lê ao abrir, em **Atualizar** e ao voltar de algo que ela abriu; nunca em laço, para não segurar a distro. Com ela desligada, não entra. A página devolve só o caminho, e o programa o procura na última lista lida ([decisão 0029](../decisoes/0029-projetos-git.md)) |
| **Avisar a bandeja** | Depois de uma ação, a janela abre o programa com `--mudou`. A bandeja aberta se atualiza; sem bandeja, ele sai na hora |
| **Abas** | `Tabs` em `componentes.js`. Só o painel rola; o topo, as abas e o rodapé ficam. A aba aberta continua a mesma quando a tela é refeita |
| **Perguntas na própria linha** | `Confirm` em `componentes.js`, com o foco em Cancelar. Quem confere o alvo de novo é o `core/`, com a trava na mão |
| **Perfis** | `profiles.rs` monta a lista para as duas janelas e diz o que a troca muda. Trocar não liga, desliga nem reinstala nada |
| **Configurações** | `preferences.rs`. Ativar um perfil vale na hora. Ao salvar o resto, grava só o que a pessoa mudou. Com a abertura automática ligada, refaz a entrada dela, porque a de versões anteriores não traz `--ao-entrar` |
| **Versão e atualizações** | No fim de **Geral**. A consulta sai do Rust, pelo `curl` do sistema; a página continua sem rede. A página pede para abrir "a versão achada", sem dizer qual: o endereço é do programa |
| **Ligar ao iniciar** | Só com `--ao-entrar` e a preferência ligada. Sem pergunta e sem aviso, a não ser que falhe: aí avisa uma vez e não insiste |
| **Página** | `app/janela/`, em módulos: `inicio.js` é a entrada, `janela.js` e `janela.css` são comuns, `componentes.js` traz as peças, e cada janela tem o arquivo das telas dela. O que cada tela recebe está em `screens.rs` |

Conferido em 01/01/2027, em contêiner, com tela virtual e um Docker simulado, só pelo teclado: abrir, segunda abertura, Esc e Enter na
pergunta, desligar, ligar e fechar sem deixar processo. Com um anfitrião de ícones simulado: o menu em cada estado, salvar as
configurações, sair, abrir pela entrada automática gravada e encontrar o ambiente ligado. **Falta um Windows e um GNOME em uso.**

## A janela de preparação
[Decisão 0018](../decisoes/0018-janela-so-para-preparar.md). O fluxo é do `core/`, e a CLI usa o mesmo em `workmode init` e `workmode setup`:

```
 core/preparation/draft.rs    perguntas, padrões e perfil conferido
 core/preparation/setup.rs    lê a simulação, decide a próxima etapa e quando parar   ◄── Talk: mostrar e perguntar
       │ Host
 platform/setup.rs   setup.ps1, permissão de administrador, RunOnce; no Linux, só consultas
```

| Assunto | Como é |
|---|---|
| **Processo** | O mesmo executável, com `--preparar`, `--criar`, que começa nas perguntas, ou, depois de reiniciar, `--continuar`. Ao fechar, termina inteiro. Dentro da bandeja, a página deixava cerca de 80 MB para trás |
| **Abrir** | A janela só aparece com a página criada: no Windows, fechar antes disso prendia o processo. Na primeira vez, o WebView2 pode levar quase dez segundos |
| **Página** | `app/janela/`, embutida no programa. Só desenha: recebe a tela pronta e devolve o que a pessoa fez, por um único comando. Sem rede, pela política de conteúdo, e sem permissão do Tauri |
| **Textos do computador** | Entram sempre como texto, nunca como HTML |
| **Simulação** | A saída do `setup.ps1 -DryRun`. Sem a linha de resumo, é erro, não lista vazia |
| **Administrador** | Uma só vez, para os componentes de máquina que faltam. O resultado vem do log que o setup grava na conta. Sem log novo, ele não rodou nesta conta |
| **Senhas** | Digitadas no terminal que o setup abre. Não passam pelo Workmode |
| **Retomada** | `RunOnce` da conta, criado só quando falta reiniciar. Toda abertura, desistência ou falha o apaga, e desinstalar também |
| **Fechar no meio** | A etapa em andamento termina sozinha na janela dela, e nenhuma outra começa. O processo espera por ela, para manter a trava |
| **Ao terminar** | Abre a bandeja ou, se ela já estiver aberta, a atualiza |

Conferido em 01/01/2027, em contêiner, com tela virtual: criar o perfil, lista, fechar pelo botão e pelo X, segunda abertura e abertura sem bandeja.
Aberta, a janela ocupou cerca de 280 MB em um executável sem otimização; fechada, nada. Em um Windows descartável do GitHub: abrir, desenhar a primeira tela, fechar
logo na primeira abertura e não deixar processo. **Falta o Windows em uso**: provas L3 e L4 da
[Fase 4](../planos/fase-4-lancamentos-e-instalador-windows.md#provas-na-vm).

## No Linux nativo
O menu, o `core/` e as proteções são os mesmos. O que muda:

| Assunto | No Linux |
|---|---|
| **Tudo no menu** | O sistema não mostra dica nem avisa do clique no ícone: o estado e a memória estão na primeira linha |
| **Consulta** | Sempre completa. Não há distro para acordar, e com o Docker parado ele não é chamado |
| **Sem onde mostrar o ícone** | O GNOME depende de uma extensão. A bandeja pergunta ao D-Bus (`org.kde.StatusNotifierWatcher`). Sem resposta em 2 s, um diálogo explica, mostra o estado, e o programa fecha |
| **Abrir ao entrar na conta** | Grava em `~/.config/autostart`. Aberta assim, espera a barra por até 60 s e, sem ela, fecha sem diálogo |
| **Pergunta do `off`** | Feita direto no GTK. Pelo plugin do Tauri, Esc e fechar voltariam iguais ao segundo botão, que é o `Desligar` |

Conferido em 31/12/2026, em contêiner, com tela virtual, D-Bus, um anfitrião de ícones simulado e Docker de verdade: menu, ligar,
desligar, Enter, Esc, fechar, abertura automática, segunda abertura e Sair. **Falta o GNOME de verdade**
([U4](../planos/fase-5-linux.md#provas-na-vm)). Ocupou 76 MB em um executável sem otimização.

## Compilar e testar fora do Windows
Conferido em 27/12/2026, antes da implementação, com um projeto descartável: Tauri 2.13.1 e os plugins de diálogo, instância
única e abrir com o sistema, na mesma imagem de `tests/rust`. O último plugin não entrou no projeto, que usa a `auto-launch`
direto. O executável **não foi rodado**.

| Pergunta | Resultado |
|---|---|
| Compila para Windows a partir do contêiner atual? | Sim, para `x86_64-pc-windows-gnu`: 1 min 14 s em release, 12,7 MB |
| O executável basta? | Não: nesse alvo ele sai com um `WebView2Loader.dll` (161 KB), que deve ir na mesma pasta |
| Compila para Linux no contêiner atual? | Na Fase 3, não: pedia as bibliotecas do GTK. Desde a Fase 5, sim |
| `unsafe_code = "forbid"` continua valendo? | Sim, menos em `platform/src/apps.rs` e `platform/src/disk.rs` (decisões [0020](../decisoes/0020-liberar-memoria-sem-fechar-nada.md), [0021](../decisoes/0021-agir-em-uma-coisa-so.md) e [0022](../decisoes/0022-compactar-o-disco-do-wsl.md)) |
| Versão mínima do Rust | O Tauri 2.13.1 pede 1.92, e o projeto passou a declarar o mesmo. O contêiner usa 1.99.1 |
| Dependências | 422 pacotes no `Cargo.lock` do teste. O do projeto passou de cerca de 20 para 430 |

Consequências:
- Na Fase 3, o Tauri entrava só no alvo Windows. Com a bandeja do Linux, a imagem de teste passou a trazer o GTK e o WebKitGTK.
- O que decide o menu fica em módulo sem Tauri, testado à parte.
- `app/` é compilado e passa pelo `clippy` nos dois alvos, dentro do `tests/run.sh`.
- As dependências ficam compiladas na imagem de teste. Ela só é refeita quando um `Cargo.toml` ou o `Cargo.lock` muda; nesse dia, a
  suíte leva cerca de 7 minutos a mais.
- A documentação do Tauri recomenda o alvo MSVC. O alvo GNU serve para a Fase 3; o instalador da Fase 4 deve rever isso.

Fontes: [bandeja](https://v2.tauri.app/learn/system-tray/), [instância única](https://v2.tauri.app/plugin/single-instance/),
[abrir com o sistema](https://v2.tauri.app/plugin/autostart/), [diálogos](https://v2.tauri.app/plugin/dialog/),
[pré-requisitos](https://v2.tauri.app/start/prerequisites/) e [versões do Tauri](https://crates.io/crates/tauri).
