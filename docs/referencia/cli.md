# CLI `workmode`

> **Em construção.** Funcionam `--version`, `--help`, a leitura do perfil e todas as regras, testadas com um ambiente
> simulado. `status`, `on`, `pause` e `off` ainda **recusam rodar** com código `1`: a ligação com o Windows chega nas tarefas
> 4 a 7 da [Fase 2](../planos/fase-2-ciclo-na-cli.md).

```
workmode <status|on|pause|off> --profile <arquivo.json> [--dry-run] [--yes] [--json]
```

| Comando | O que fará | Pede confirmação |
|---|---|---|
| `status` | Mostra estado, consumo e o que está aberto. Não liga nada | — |
| `on` | Liga a distro, a mantém ligada e sobe os serviços do perfil | Não |
| `pause` | Para os contêineres e descarrega os modelos do Ollama | Não |
| `off` | Faz o mesmo que `pause` e encerra a distro do perfil | **Sim** |

| Opção | Efeito |
|---|---|
| `--profile` | Perfil do setup. Obrigatório. Campos em [perfil e componentes](perfil-e-componentes.md) |
| `--dry-run` | Só mostra o que seria feito (só `on`, `pause` e `off`). Vale mais que `--yes` |
| `--yes` | Não pergunta (só `on`, `pause` e `off`). O que não foi salvo na distro se perde |
| `--json` | Responde em JSON, em uma linha, e nunca pergunta |

## Códigos de saída

| Código | Quando |
|---|---|
| `0` | Feito, ou nada a fazer |
| `1` | Erro ou recusa |
| `2` | Simulação com algo a fazer, falta de confirmação, cancelamento ou ambiente que mudou durante a pergunta |

## Proteções do `off`
- Lista contêineres, sessões e modelos antes de perguntar.
- Se algo mudar entre a lista e a resposta, não faz nada e pede para rodar de novo.
- Se não conseguir ler o que está aberto, não encerra nada.
- Se uma etapa falhar, para ali: a distro não é encerrada com contêiner ainda rodando.
- É recusado quando chamado de dentro da própria distro.
- Encerra só a distro do perfil, nunca o WSL inteiro, e não apaga nada.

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
| `plan` | `actions`, `warnings` e `needsConfirmation` |
| `completed` | Quantas ações terminaram |
| `gainedMb` | Variação da memória disponível no sistema. Pode ser negativa |
| `error` | Motivo do erro ou da recusa |

Erro de digitação no comando sai em texto, mesmo com `--json`, com código `1`.
