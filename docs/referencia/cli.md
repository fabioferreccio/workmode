# CLI `workmode`

> **Ainda não provada em uso real.** No Windows, os quatro comandos só foram testados com um WSL simulado; as provas que faltam estão
> na [Fase 2](../planos/fase-2-ciclo-na-cli.md). No Linux nativo, o ciclo passou com um Docker de verdade em um contêiner, mas não em
> uma máquina em uso; o que falta está na [Fase 5](../planos/fase-5-linux.md).

Roda no Windows e no Linux nativo. **Dentro do WSL, recusa**: lá, quem controla o ambiente é o `workmode.exe`, no Windows.

As seções abaixo descrevem o Windows. O que muda está em [No Linux nativo](#no-linux-nativo).

```
workmode <status|on|pause|off> --profile <arquivo.json> [--dry-run] [--yes] [--json]
```

| Comando | O que faz | Pede confirmação |
|---|---|---|
| `status` | Mostra estado, consumo e o que está aberto. Não liga nada | — |
| `on` | Liga a distro, a mantém ligada e sobe os serviços do perfil | Não |
| `pause` | Para os contêineres e descarrega os modelos do Ollama | Não |
| `off` | Faz o mesmo que `pause` e encerra a distro do perfil | **Sim** |

| Opção | Efeito |
|---|---|
| `--profile` | Perfil do setup. Obrigatório. Campos em [perfil e componentes](perfil-e-componentes.md) |
| `--dry-run` | Só mostra o que seria feito (só `on`, `pause` e `off`). Vale mais que `--yes` |
| `--yes` | Confirma o `off` sem perguntar: o que não foi salvo na distro se perde. O `on` e o `pause` aceitam a opção, mas nunca perguntam |
| `--json` | Responde em JSON, em uma linha, e nunca pergunta |

Passo a passo e solução de problemas: [usar a CLI](../guias/usar-a-cli.md).

## O que o `status` consulta
- **Distros ligadas:** pergunta ao serviço do WSL, que não precisa da VM.
- **Memória:** contadores do Windows.
- **Modelos:** API do Ollama desta conta, na porta do perfil.
- **Contêineres e sessões:** só com a distro já ligada, porque é preciso entrar nela. Entrar reinicia a contagem de
  ociosidade; por isso, não rode o `status` em laço se quiser que ela pare sozinha.

As sessões aparecem só com nomes fixos, como `claude`, `nvim` ou `terminal (2)`: sem usuário, pasta ou argumento. São
reconhecidos os agentes, editores e terminais listados em `core/src/inventory.rs`; outro programa aberto não aparece, mas o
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

## No Linux nativo
Não há distro nem VM, e o Docker é da máquina toda. Por isso os comandos alcançam menos coisa
(decisões [0015](../decisoes/0015-perfil-e-desligar-no-linux.md) e [0016](../decisoes/0016-servicos-da-conta-no-linux.md)):

| Comando | O que faz |
|---|---|
| `status` | Mostra os contêineres, os serviços da conta que estão no perfil, os modelos, a memória disponível e a soma dos contêineres. Não lista terminais, editores nem agentes |
| `on` | Espera o Docker, sobe os contêineres do perfil e liga os serviços da conta. Se o Docker estiver parado, o próprio sistema costuma iniciá-lo |
| `pause` | Para **só os contêineres dos serviços do perfil** e descarrega os modelos do Ollama. Não mexe nos serviços da conta |
| `off` | Para os serviços da conta e faz o mesmo que `pause`, com confirmação. No fim, diz quantos parou |

- O `off` **não desliga o computador**, nem encerra terminal, editor, agente ou o serviço do Docker.
- Contêiner fora do perfil continua rodando, e o comando avisa quantos são. Um contêiner é do perfil quando foi criado por um arquivo
  de `lifecycle.composeFiles`, com o mesmo caminho.
- **Serviços da conta** são os de `lifecycle.userServices`, controlados com `systemctl --user`. Quem os para é o `systemd`, que por
  padrão mata o que não parar em 90 s. Um serviço que liga e cai é informado como erro.
- O estado é `on` com algum contêiner do perfil de pé, `paused` só com serviços da conta e `off` sem nenhum dos dois. Em um perfil sem
  `composeFiles`, os serviços da conta bastam para `on`.
- No JSON, `snapshot.distro` é `native`, e `usage.containersMb` traz a soma dos contêineres; `snapshot.services` traz os serviços da conta ativos, se houver. Os campos da VM ficam em zero.
- Nenhum comando pede senha de administrador. A conta precisa ter acesso ao Docker.

## Códigos de saída

| Código | Quando |
|---|---|
| `0` | Feito, ou nada a fazer |
| `1` | Erro ou recusa, inclusive quando outra operação do Workmode está em andamento |
| `2` | Simulação com algo a fazer, falta de confirmação, cancelamento ou ambiente que mudou durante a pergunta |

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
| `result` | `done`, `nothing`, `planned`, `needsConfirmation`, `cancelled`, `changed` ou `failed` |
| `state`, `snapshot`, `usage` | Estado, inventário e consumo |
| `notes` | No `status`: o que explica um ambiente pela metade e o que fazer |
| `plan` | `actions`, `warnings` e `needsConfirmation` |
| `completed` | Quantas ações terminaram |
| `gainedMb` | Variação da memória disponível no sistema. Pode ser negativa |
| `error` | Motivo do erro ou da recusa |

Erro de digitação no comando sai em texto, mesmo com `--json`, com código `1`.
