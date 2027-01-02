# CLI `workmode`

> **Ainda não provada em uso real.** No Windows, os comandos só foram testados com um WSL simulado; as provas que faltam estão
> na [Fase 2](../planos/fase-2-ciclo-na-cli.md). No Linux nativo, o ciclo passou com um Docker de verdade em um contêiner, mas não em
> uma máquina em uso; o que falta está na [Fase 5](../planos/fase-5-linux.md).

Roda no Windows e no Linux nativo. **Dentro do WSL, recusa**: lá, quem controla o ambiente é o `workmode.exe`, no Windows.

As seções abaixo descrevem o Windows. O que muda está em [No Linux nativo](#no-linux-nativo).

```
workmode <status|on|pause|off|reclaim|compact> --profile <arquivo.json> [--dry-run] [--yes] [--json]
workmode <stop|unload|end> <nome> --profile <arquivo.json> [--in <environment|computer>] [--dry-run] [--yes] [--json]
workmode ollama [start|stop|manage|system] --profile <arquivo.json> [--dry-run] [--yes] [--json]
workmode projects --profile <arquivo.json> [--json]
workmode <lazygit|terminal> <projeto> --profile <arquivo.json> [--dry-run] [--json]
workmode check-update [--include-prereleases] [--json]
```

| Comando | O que faz | Pede confirmação |
|---|---|---|
| `status` | Mostra estado, consumo, o que está aberto e quem mais ocupa memória. Não liga nada | — |
| `on` | Liga a distro, a mantém ligada e sobe os serviços do perfil | Não |
| `pause` | Para os contêineres e descarrega os modelos do Ollama | Não |
| `off` | Faz o mesmo que `pause` e encerra a distro do perfil | **Sim** |
| `reclaim` | Libera memória sem fechar nada. [Detalhes](#o-que-o-reclaim-faz) | Não |
| `compact` | Com o ambiente desligado, diminui o disco virtual do WSL no Windows. [Detalhes](#o-que-o-compact-faz) | Não |
| `stop <contêiner>` | Para um contêiner | **Sim** |
| `unload <modelo>` | Descarrega um modelo do Ollama e devolve a memória de vídeo | Não |
| `end <programa>` | Encerra um programa da sua conta. [Detalhes](#o-que-o-end-pode-encerrar) | **Sim** |
| `ollama` | Mostra, liga ou para o servidor do Ollama, ou muda quem cuida dele. [Detalhes](#o-servidor-do-ollama) | Só ao parar com modelo carregado |
| `projects` | Lista os projetos Git, com a branch e o que mudou em cada um. [Detalhes](#os-projetos) | — |
| `lazygit <projeto>`, `terminal <projeto>` | Abre o lazygit, ou um terminal, na pasta do projeto | Não |
| `check-update` | Mostra a versão instalada, o que mudou nela e se há uma mais nova. [Detalhes](#verificar-atualizações) | — |

| Opção | Efeito |
|---|---|
| `--profile` | Perfil do setup. Obrigatório. Campos em [perfil e componentes](perfil-e-componentes.md) |
| `--dry-run` | Só mostra o que seria feito (menos no `status` e no `projects`). Vale mais que `--yes` |
| `--in` | No `end`, diz onde procurar quando há programas de mesmo nome no ambiente (`environment`) e fora dele (`computer`) |
| `--yes` | Confirma o `off`, o `stop` e o `end` sem perguntar: o que não foi salvo se perde. O `on`, o `pause`, o `unload` e o `reclaim` aceitam a opção, mas nunca perguntam |
| `--json` | Responde em JSON, em uma linha, e nunca pergunta |

Valem para os comandos acima, com as exceções da tabela. O `automation`, que não usa perfil, está [mais abaixo](#agir-sozinho). Para criar o perfil e preparar o computador, veja [abaixo](#preparar-o-computador).

Passo a passo e solução de problemas: [usar a CLI](../guias/usar-a-cli.md).

## Preparar o computador

```
workmode init  [--profile <arquivo.json>] [respostas] [--dry-run] [--yes] [--json]
workmode setup [--profile <arquivo.json>] [--overwrite <a,b>] [--dry-run] [--yes] [--json] [--wait]
```

| Comando | O que faz |
|---|---|
| `init` | Pergunta o que precisa, confere e grava o perfil. Nunca troca um que já existe |
| `setup` | No Windows, mostra o que está certo, falta ou difere do perfil, pede confirmação, instala o que falta e liga o ambiente. No Linux nativo, só confere os pré-requisitos e liga |

Sem `--profile`, os dois usam `%USERPROFILE%\.workmode\perfil.json` no Windows e `~/.config/workmode/perfil.json` no Linux. Sem perfil nenhum,
o `setup` começa pelas perguntas do `init`.

**Respostas do `init`.** O que não vier como opção é perguntado. Com `--yes`, usa o padrão:

| Opção | Valor | Onde |
|---|---|---|
| `--mode` | `primary` ou `secondary` | Windows |
| `--contas-secundarias`, `--edge` | Lista; sim ou não | Windows, conta principal |
| `--empresa`, `--areas`, `--git-nome`, `--git-email` | Texto; `--areas` é lista | Windows |
| `--memoria` | GB inteiros para o Ubuntu. Padrão: metade da memória, até 12 (principal) ou 8 (secundária) | Windows |
| `--modelos`, `--gpu`, `--chave-ssh` | Sim ou não | Windows |
| `--servicos`, `--porta-ollama` | Serviços `systemd` da conta; porta | Linux |
| `--compose` | Arquivos do Docker Compose, com o caminho completo no Linux | Os dois |

Listas são separadas por vírgula. Os demais campos do [perfil](perfil-e-componentes.md) saem do exemplo do projeto e podem ser
editados depois.

**No `setup` do Windows:**
- Quem instala é o `setup.ps1`, da pasta `setup` que fica ao lado do programa. O instalador e o `.zip` já a trazem.
- Componente que existe diferente do perfil só muda se você confirmar, ou com `--overwrite`.
- A permissão de administrador é pedida pelo Windows só na etapa da máquina, e a conta secundária nunca a pede. Aberto como
  administrador, o comando se recusa.
- Se faltar reiniciar, ele avisa e agenda a continuação para a próxima entrada na mesma conta (`RunOnce`). Rodar o `setup` de novo,
  desistir ou falhar apaga esse agendamento. Ele não reinicia o computador nem encerra o WSL por você.
- `--yes` dispensa a confirmação, mas não a permissão do Windows nem as senhas do Ubuntu e da chave SSH.
- `--wait` espera Enter no fim. É como a continuação abre, para a janela não sumir antes de você ler.

## O que o `status` consulta
- **Distros ligadas:** pergunta ao serviço do WSL, que não precisa da VM.
- **Memória:** contadores do Windows.
- **Modelos:** API do Ollama desta conta, na porta do perfil.
- **Contêineres e sessões:** só com a distro já ligada, porque é preciso entrar nela. Entrar reinicia a contagem de
  ociosidade; por isso, não rode o `status` em laço se quiser que ela pare sozinha.
- **Memória de vídeo:** `nvidia-smi`, que vem com o driver da NVIDIA. Sem placa NVIDIA, a linha não aparece, e isso não é falha. O que volta
  ao descarregar os modelos é o que o Ollama informa que eles ocupam na placa. No `--json`, é o campo `vram`. O `pause`, o `off` e o
  `reclaim` medem antes e depois, se havia modelo carregado.
- **Disco do WSL:** tamanho do `.vhdx` da distro e espaço livre na unidade, pelo registro do WSL. Não liga a distro. Se não der para ver, a
  linha não aparece. No `--json`, é o campo `disk`.
- **Maior consumo de memória:** contador do Windows, para os aplicativos; `ps` e `docker stats`, para o que está na distro, também só
  se ela já estiver ligada.

O ranking traz os 5 maiores do ambiente e os 5 maiores do resto do computador, somados por nome. Sai **só o nome** do programa ou do
contêiner e quanto ele ocupa: argumento, pasta, usuário e título de janela nunca aparecem. A VM do WSL não entra na lista do Windows,
porque o que há dentro dela já está na do ambiente. No Windows, o valor é a memória privada, a mesma do Gerenciador de Tarefas. Na
distro, a soma dos processos é aproximada, porque eles compartilham partes. Se algo não puder ser medido, o resto do `status` continua.

As sessões aparecem só com nomes fixos, como `claude`, `nvim` ou `terminal (2)`: sem usuário, pasta ou argumento. São
reconhecidos os agentes, editores e terminais listados em `core/src/environment/inventory.rs`; outro programa aberto não aparece, mas o
`off` também o encerra. Nome de contêiner e caminho do Compose aparecem como estão. A CLI não grava log.

## Como o `on` mantém a distro ligada
O WSL para a distro quando não há mais nada do Windows aberto nela, mesmo com contêineres rodando. Por isso o `on` abre um
`wsl.exe` oculto que só espera, reconhecido pelo nome `workmode-hold`. Ele continua vivo depois de fechar o terminal e
termina com o `off` ou ao sair da conta do Windows.

| Espera | Prazo |
|---|---|
| Distro ligada | 60 s |
| Docker respondendo | 120 s |
| Cada arquivo do Compose, inclusive baixar imagens | 15 min |

Passou do prazo, o `on` para ali e diz o motivo. Rodar de novo continua de onde parou, sem duplicar nada. O `on` não espera
cada serviço ficar saudável: só o `docker compose up -d` terminar.

## O que o `reclaim` faz
Nenhum terminal, editor, agente, contêiner ou aplicativo é fechado, e uma distro parada continua parada
([decisão 0020](../decisoes/0020-liberar-memoria-sem-fechar-nada.md)). As etapas não dependem uma da outra:

| Etapa | O que acontece | A memória volta de fato? |
|---|---|---|
| Modelos do Ollama | Saem da memória. O que estiver respondendo termina antes | Sim |
| Cache do Linux, com a distro ligada | É gravado o que falta, e a VM do WSL devolve o cache ao Windows | Sim |
| Aplicativos da sua conta do Windows | O Windows tira da memória as páginas paradas | **Em parte:** elas vão para a espera ou para o arquivo de paginação e voltam quando o aplicativo as usa |

- Depois dele, os aplicativos e a leitura de arquivos no Linux podem ficar mais lentos por alguns instantes.
- Ficam como estão as partes do Windows, o WSL, o Ollama, o próprio Workmode e o que roda em outra conta ou como administrador.
- No fim, mostra a memória da VM e a memória livre, antes e depois. A medida espera até 20 s a VM devolver a memória.
- Se uma etapa falhar, as outras são feitas mesmo assim, e o código de saída é `1`. Etapa que não cabia fazer não é falha.
- Não roda junto com outra operação do Workmode.

## O que o `end` pode encerrar
O nome é o que aparece no `status`, e o comando alcança todos os processos da sua conta com esse nome
([decisão 0021](../decisoes/0021-agir-em-uma-coisa-so.md)).

- **Nunca encerra** partes do sistema, Docker, WSL, Ollama, terminais, serviços do perfil, programas de outra conta ou abertos como
  administrador, nem o próprio Workmode. Nesses casos, recusa e sai com `1`.
- **No Windows,** um programa com janela recebe o mesmo pedido do X e pode perguntar se você quer salvar. Um sem janela à vista é
  encerrado direto. Na distro e no Linux, vai o sinal comum de terminar.
- **Nada é forçado depois disso.** Ele espera até 10 s e, se algum processo continuar aberto, diz quantos e sai com `2`. No `--json`, o
  resultado é `stillOpen`, com a quantidade em `processesLeft`.
- No `status --json`, o campo `action` de cada item do ranking diz o que dá para fazer: `end`, `stop` ou nada, quando o campo não vem.

## O que o `compact` faz
O arquivo `.vhdx` que guarda a distro cresce com o uso e não diminui quando você apaga algo lá dentro. O `compact` devolve esse espaço ao
Windows ([decisão 0022](../decisoes/0022-compactar-o-disco-do-wsl.md)):

- **Exige o ambiente desligado.** Ligado ou pausado, recusa e sai com `1`. Se a VM do WSL ainda segurar o disco, espera até 2 minutos.
- **Nenhum arquivo do Linux é apagado,** e não pede administrador.
- Mede antes e depois e mostra quanto voltou. Pode levar minutos. Não abra o Ubuntu nem desligue o computador até terminar.
- Com `--dry-run`, mostra o tamanho atual e se dá para compactar. Quanto volta só se sabe compactando.
- No Linux nativo não há `.vhdx`: diz isso e sai com `0`.

## O servidor do Ollama

| Comando | O que faz |
|---|---|
| `ollama` | Mostra se ele está ligado, se inicia com o sistema e quem cuida dele |
| `ollama start`, `ollama stop` | Liga ou para na hora, sem mexer no resto do ambiente |
| `ollama manage` | O Workmode passa a cuidar dele: o `on` o liga, o `off` o para, e ele deixa de iniciar com o sistema |
| `ollama system` | Volta a iniciar com o sistema, e o `on` e o `off` não mexem nele |

- **O padrão é não mexer.** Sem o `manage`, ou a mesma escolha em **Configurações → Geral**, o Workmode só lê o estado.
- O `manage` e o `system` não ligam nem param o servidor agora. O `pause` nunca o para: só descarrega os modelos.
- **No Windows,** o atalho de inicialização do Ollama é guardado em `%LOCALAPPDATA%\workmode\ollama` e volta com o `system`. Antes de remover o
  Workmode, rode `ollama system` se quiser o início automático de volta.
- **No Linux,** com o Ollama como serviço da sua conta (`systemctl --user`), nada pede senha. Se ele for um serviço do sistema, o que o
  instalador oficial cria, só funciona se a sua conta puder usar o `sudo` sem senha; se não puder, o comando explica e mostra o que rodar.
- Aberto à mão, ou por outra conta, ele só é mostrado.

Motivos: [decisão 0024](../decisoes/0024-servidor-do-ollama.md).

## Os projetos
```
$ workmode projects --profile perfil.json
pessoal:
  notas           feat/busca            1 preparado, 2 alterados, 1 novo
  site            main                  sem alterações
trabalho:
  cliente-a/loja  fix/login             2 em conflito
  cliente-b/site  commit solto 1a2b3c4  sem alterações
```

- **Onde procura:** em `~/projetos`, no ambiente, até três pastas abaixo. A primeira é a área. Não entra em repositório, em pasta escondida, em
  `node_modules` nem em link.
- **Ordem:** em cada área, primeiro os que têm conflito, depois os alterados, os que não deu para ler e os sem alterações.
- **Só lê:** não usa a rede, não altera o repositório e não atrapalha quem está trabalhando nele. Com a distro desligada, recusa em vez de
  ligá-la. Um filtro configurado no repositório, como o do Git LFS, roda como em qualquer `git status`.
- **Cada projeto tem 5 s.** O que não responder aparece com o motivo, e os outros continuam na lista.
- **Qual projeto:** o `lazygit` e o `terminal` aceitam o caminho (`trabalho/cliente-a/loja`) ou, se só um projeto tiver aquele nome, o nome
  (`loja`). O que não está na lista não abre.
- **No `--json`,** `projects` traz `area`, `name`, `path` e `state`: com `read`, vêm `branch` ou `commit` e as contagens `conflicts`, `staged`,
  `modified` e `untracked`; com `unreadable`, vem `reason`. `lazygit` diz se ele está instalado no ambiente.

Motivos: [decisão 0029](../decisoes/0029-projetos-git.md).

## Verificar atualizações
```
$ workmode check-update
Versão instalada: 0.7.0
  Adicionado:
    - …

Nenhuma versão estável é mais nova que a sua, a 0.7.0. Há um pré-lançamento mais novo: 0.8.0. Para vê-lo, inclua os pré-lançamentos.
```

- **Só avisa:** mostra o que mudou na versão nova e o endereço dela. Não baixa nem instala nada.
- **Só consulta quando você pede.** Uma vez, na lista pública do GitHub, sem conta e com prazo de 15 s. Nenhum dado seu vai no pedido, mas o GitHub vê o
  endereço IP de quem consulta, como qualquer site. É a única vez que o Workmode usa a internet.
- **Pré-lançamentos** entram com `--include-prereleases` ou com a opção ligada em **Configurações → Geral**. Sem eles, o comando só avisa que existem.
- **Nunca oferece uma versão menor** que a instalada.
- **Usa o `curl` do sistema.** O Windows 11 já o traz; no Ubuntu, o `apt` o instala junto com o `.deb`, por padrão. Se ele faltar, `sudo apt install curl`. Sem ele, sem internet ou com o limite de consultas do GitHub
  esgotado, a versão instalada e as mudanças dela aparecem, e o comando sai com `1` e o motivo.
- **Saída:** `0` se a consulta funcionou, com ou sem versão nova. No `--json`, a versão nova está em `update.available`.
- **Não usa `--profile`** e funciona também dentro do WSL.

Motivos: [decisão 0030](../decisoes/0030-verificar-atualizacao.md).

## Agir sozinho
```
workmode automation [--idle <minutos|off>] [--idle-action <pause|off>] [--daily <HH:MM|off>] [--daily-action <pause|off>]
                    [--days <weekdays|all>] [--off-with-sessions <yes|no>] [--dry-run] [--json]
```

Sem opções, mostra as regras em vigor. Com elas, muda só o que foi pedido. São as mesmas da aba **Automação** das configurações, e
**quem age é a bandeja**: com ela fechada, nada acontece ([decisão 0023](../decisoes/0023-pausar-sozinho.md)).

| Opção | Padrão | O que faz |
|---|---|---|
| `--idle` | Desligada; 30 minutos | Age depois desse tempo, de 5 a 720 minutos, sem ninguém no teclado **e** com o ambiente parado |
| `--daily` | Desligada; 19:00 | Age nesse horário, mesmo com você usando o computador. Só se a bandeja estava aberta quando ele passou |
| `--days` | `weekdays` | De segunda a sexta (`weekdays`) ou todos os dias (`all`), para o `--daily` |
| `--idle-action`, `--daily-action` | `pause` | `pause` para os contêineres e descarrega os modelos. `off` também desliga o ambiente |
| `--off-with-sessions` | `no` | Com `no`, o `off` vira pausa se houver terminal, editor ou agente aberto. Com `yes`, **eles são fechados, e o que não foi salvo se perde** |

- "Ambiente parado" é usar menos de um quarto de um núcleo do processador. Uma compilação conta como uso. No Linux nativo, conta o
  computador todo.
- No Linux, `--idle` depende do GNOME. Em outro ambiente gráfico, a bandeja avisa que a regra não funciona.
- No Linux nativo o Workmode não lê sessões, e o `off` não fecha nenhuma.

## No Linux nativo
Não há distro nem VM, e o Docker é da máquina toda. Por isso os comandos alcançam menos coisa
(decisões [0015](../decisoes/0015-perfil-e-desligar-no-linux.md) e [0016](../decisoes/0016-servicos-da-conta-no-linux.md)):

| Comando | O que faz |
|---|---|
| `status` | Mostra os contêineres, os serviços da conta que estão no perfil, os modelos, a memória disponível e a soma dos contêineres. Não lista terminais, editores nem agentes |
| `on` | Espera o Docker, sobe os contêineres do perfil e liga os serviços da conta. Se o Docker estiver parado, o próprio sistema costuma iniciá-lo |
| `pause` | Para **só os contêineres dos serviços do perfil** e descarrega os modelos do Ollama. Não mexe nos serviços da conta |
| `off` | Para os serviços da conta e faz o mesmo que `pause`, com confirmação. No fim, diz quantos parou |
| `reclaim` | Descarrega os modelos e libera o cache, este só se a sua conta puder usar o `sudo` sem senha. O Linux já conta o cache como memória disponível, e por isso o número quase não muda |

- No ranking do `status`, o ambiente é o que o perfil declara, mais o Docker, o Ollama e os agentes. O resto, inclusive contêiner de outro
  uso, fica na lista do computador.
- O `off` **não desliga o computador**, nem encerra terminal, editor, agente ou o serviço do Docker.
- Contêiner fora do perfil continua rodando, e o comando avisa quantos são. Um contêiner é do perfil quando foi criado por um arquivo
  de `lifecycle.composeFiles`, com o mesmo caminho.
- **Serviços da conta** são os de `lifecycle.userServices`, controlados com `systemctl --user`. Quem os para é o `systemd`, que por
  padrão mata o que não parar em 90 s. Um serviço que liga e cai é informado como erro.
- O estado é `on` com algum contêiner do perfil de pé, `paused` só com serviços da conta e `off` sem nenhum dos dois. Em um perfil sem
  `composeFiles`, os serviços da conta bastam para `on`.
- No JSON, `snapshot.distro` é `native`, e `usage.containersMb` traz a soma dos contêineres; `snapshot.services` traz os serviços da conta ativos, se houver. Os campos da VM ficam em zero.
- `projects`, `lazygit` e `terminal` funcionam direto em `~/projetos`, sem precisar ligar nada.
- Nenhum comando pede senha de administrador. A conta precisa ter acesso ao Docker.

## Códigos de saída

| Código | Quando |
|---|---|
| `0` | Feito, ou nada a fazer |
| `1` | Erro ou recusa, inclusive quando outra operação do Workmode está em andamento |
| `2` | Simulação com algo a fazer, falta de confirmação, cancelamento, ambiente que mudou durante a pergunta, programa que continua aberto depois do `end` ou, no `setup`, falta reiniciar |

## Proteções do `off`
- Lista contêineres, sessões e modelos antes de perguntar.
- Se algo mudar entre a lista e a resposta, não faz nada e pede para rodar de novo.
- Se não conseguir ler o que está aberto, não encerra nada.
- Pede a cada contêiner para parar e espera o prazo do perfil. **Não força**: quem não para continua rodando, e o `off` diz
  qual foi. O mesmo vale para o `pause`.
- Se uma etapa falhar, para ali: a distro não é encerrada com contêiner ainda rodando, nem com um que subiu no meio.
- É recusado quando chamado de dentro da própria distro. Um PowerShell aberto a partir do Ubuntu escapa dessa conferência se o
  comando for digitado nele depois: use um terminal do Windows.
- Encerra só a distro do perfil, nunca o WSL inteiro, e não apaga nada.

Depois de encerrar, espera até 2 minutos a VM do WSL parar e mostra quanto de memória voltou. Com outra distro ligada, não
espera, porque a VM não vai parar.

## Estados

| Estado | Significado |
|---|---|
| `off` | A distro está parada ou não instalada |
| `on` | A distro está ligada |
| `paused` | A distro está ligada, o perfil tem serviços e nenhum contêiner está rodando |

## JSON
`result` sempre aparece. Os demais campos só quando têm valor.

| Campo | Conteúdo |
|---|---|
| `result` | `done`, `nothing`, `planned`, `needsConfirmation`, `cancelled`, `changed`, `stillOpen`, `restart` ou `failed` |
| `state`, `snapshot`, `usage` | Estado, inventário e consumo, em MB. `usage.totalMb` é a memória total do computador |
| `ranking` | No `status`: `environment` e `computer`, com `name`, `mb` e, quando cabe, `action` (`end` ou `stop`); `cacheMb`, o cache do Linux que pode ser liberado; e `problems`, o que não deu para medir |
| `vram` | No `status`: `gpus`, com `name`, `usedMb` e `totalMb`; `recoverableMb`, o que volta ao descarregar os modelos; e `problem` |
| `vramFreedMb` | Quanto de memória de vídeo voltou, no `pause`, no `off` e no `reclaim` |
| `disk` | No `status` e no `compact --dry-run`, só no Windows: `path`, `mb`, `drive`, `freeMb` e `sparse` |
| `compact` | No `compact`: o disco em `before` e `after` |
| `ollama` | No `status` e no `ollama`: `running`, `atLogin`, `managed`, `systemWide` e `refusal`, o motivo de o Workmode não poder cuidar dele |
| `automation` | No `automation`: as regras em vigor |
| `installed` | No `check-update`: `version` e `notes`, com `groups` (`title` e `items`) e, se não coube tudo, `more` |
| `update` | No `check-update`: `includesPrereleases`; `available`, só se houver versão mais nova, com `version`, `prerelease`, `page` e `notes`; e `newerPrerelease`, o pré-lançamento ainda mais novo que ficou de fora |
| `projects`, `lazygit` | No `projects`: os repositórios, com os campos [acima](#os-projetos), e se o lazygit está instalado no ambiente |
| `project` | No `lazygit` e no `terminal`: o projeto aberto |
| `target`, `processesLeft` | No `stop`, no `unload` e no `end`: o alvo e quantos processos continuam abertos |
| `notes` | No `status`: o que explica um ambiente pela metade e o que fazer |
| `plan` | `actions`, `warnings` e `needsConfirmation` |
| `completed` | Quantas ações terminaram |
| `reclaim` | No `reclaim`: `before` e `after`, iguais ao `usage`, e `steps`, com `type`, `status` (`done`, `skipped` ou `failed`), `apps`, quantos aplicativos foram enxugados, e `reason` |
| `reclaimPlan` | No `reclaim --dry-run`: as etapas |
| `gainedMb` | Variação da memória disponível no sistema. Pode ser negativa |
| `error` | Motivo do erro ou da recusa |
| `profile`, `draft` | No `init`: onde o perfil foi gravado; na simulação, o perfil que seria gravado |
| `items` | No `setup`: cada componente, com `name`, `title`, `state` (`ok`, `absent`, `different` ou `failed`), `detail` e `changes`. Na simulação, todos; depois, só o que ficou faltando ou diferente |

Erro de digitação no comando sai em texto, mesmo com `--json`, com código `1`.
