# Fase 2: ligar e desligar pela CLI

**Objetivo:** comando `workmode` no Windows que liga, pausa, desliga e mostra o estado do ambiente.
**Depende de:** [Fase 0](fase-0-checklist.md) aprovada para as tarefas 4 a 8. As tarefas 1 a 3 podem começar antes.
**Situação:** tarefas 1 a 3 concluídas em 27/12/2026. As tarefas 4 a 8 estão implementadas e testadas com simulação;
a prova real espera a [Fase 0](fase-0-resultados.md), encerrada só em parte.

## Comandos

| Comando | O que faz |
|---|---|
| `workmode status` | Estado, consumo e o que está ligado. Nunca acorda a VM |
| `workmode on` | Liga a distro, espera o Docker e sobe os serviços do perfil |
| `workmode pause` | Para os contêineres e descarrega modelos do Ollama |
| `workmode off` | Pausa, encerra a distro e informa quanto voltou |

A distro gerenciada é a `Ubuntu` atual, sem migração ([decisão 0008](../decisoes/0008-ubuntu-atual-como-dedicada.md)). Ela
também tem uso pessoal, e isso torna os avisos do `off` obrigatórios.

Opções: `--profile`, `--json`, `--dry-run` e `--yes`.
Saída: `0` certo, `1` erro, `2` há pendência ou falta confirmação, como no setup atual.

## Regras do `off`
1. Mostrar o que será encerrado: contêineres, sessões abertas e agentes em execução, **inclusive os pessoais**, porque a
   distro é a mesma. Avisar que trabalho não salvo se perde.
2. Pedir confirmação. Sem terminal e sem `--yes`, sair com `2` sem alterar nada.
3. Parar os contêineres da distro com prazo. Se algum não parar, interromper e avisar.
4. Encerrar **apenas** a distro do perfil (`wsl.distro`), com `wsl --terminate`.
5. Deixar a VM parar sozinha por ociosidade. **Não usar `wsl --shutdown`**, que derrubaria outra distro aberta nesse
   intervalo. Se a prova P4 mostrar que a VM não para, rever este ponto em uma nova decisão.
6. Se outra distro estiver ligada, dizer qual e que a RAM não voltará por completo.
7. Nunca apagar volume, imagem, contêiner ou distro.
8. Se algo mudar entre a lista e a confirmação, ou se o inventário não puder ser lido, não alterar nada.
9. Se for chamado de dentro da própria distro, recusar e explicar: ele encerraria a si mesmo no meio do processo.

## Desenho

```
cli/       argumentos, pergunta e JSON
core/      estado, planos, ciclo e textos (puro, sem tocar no sistema)
       trait Platform: consultar, medir e executar uma ação do plano
       └─ platform/src/windows.rs: chama wsl.exe, a API do Ollama e contadores do Windows
```

`on`, `pause` e `off` primeiro montam um **plano**, uma lista de ações. `--dry-run` mostra o plano; a execução percorre a
mesma lista. É o equivalente ao `Invoke-Change` de hoje e permite testar sem Windows.

A distro continua em `wsl.distro`, que já existe no perfil. Os acréscimos são opcionais, para não invalidar os atuais:

```json
"lifecycle": {
  "composeFiles": ["/home/usuario/projetos/infra/compose.yaml"],
  "stopTimeoutSeconds": 30
}
```

## Tarefas

| # | Entrega | Pronto quando |
|---|---|---|
| 1 ✔ | `core/` e `cli/` em Rust, com formatação, lint e testes em contêiner no `tests/run.sh` | A CLI compila para Windows, os testes passam e `workmode --version` mostra o número do arquivo `VERSION` |
| 2 ✔ | Estado, planos e regras do `off` com plataforma falsa | Todas as regras acima têm teste, inclusive as recusas |
| 3 ✔ | `lifecycle` no esquema, nos validadores Bash, PowerShell e Rust e nos exemplos | Perfis antigos continuam válidos; os três recusam os mesmos casos |
| 4 ◐ | Inventário do que está ativo na `Ubuntu`: contêineres, terminais, agentes e editores | O aviso do `off` lista tudo o que P8 mostrou que fecha; nenhum dado pessoal vai para o log |
| 5 ◐ | `status` real no Windows | Com a VM parada, 20 consultas seguidas não a ligam |
| 6 ◐ | `on` com sessão que mantém a distro ligada | Serviços de pé 30 min sem terminal aberto |
| 7 ◐ | `pause` e `off` reais | Metas da decisão 0006; Postgres íntegro após 10 ciclos |
| 8 ◐ | Falhas forçadas e guia do usuário | Queda no meio de cada etapa não perde dados e `status` explica o estado |

✔ concluída · ◐ implementada e testada com simulação, sem a prova real da última coluna.

Detalhes de uso: [referência da CLI](../referencia/cli.md).

Cada tarefa é uma branch com testes e documentação.

## Testes
- **Contêiner, em todo commit:** planos, regras, JSON e perfis.
- **VM Windows, antes de concluir a fase:** tarefas 4 a 8. O `wsl.exe` real não roda nos contêineres.
- **Máquina física com NVIDIA, com autorização:** VRAM em zero após `off`.

### Provas reais que faltam
Na VM, com o `workmode.exe` gerado pelo [guia](../guias/usar-a-cli.md), depois da Fase 0 aprovada:

| Tarefa | Prova |
|---|---|
| 4 | P8 com terminal, editor e agente abertos: tudo o que fechou estava na lista do `off --dry-run` |
| 5 | Com a VM parada, 20 `status` seguidos: `vmmemWSL` não aparece. Windows em português e em inglês |
| 6 | `on`, fechar todos os terminais e esperar 30 min: serviços de pé. Também com `on --json` redirecionado, que não pode travar |
| 7 | 10 ciclos de `on` e `off`: memória da decisão 0006 e `carga.sh conferir` sem erro. Contêiner que ignora o pedido impede o `off` |
| 7 | `off` chamado de dentro do Ubuntu é recusado |
| 8 | Encerrar o `workmode.exe` pelo Gerenciador de Tarefas em cada etapa; `status` explica e repetir conclui |

Fora da VM, em máquina física com NVIDIA e com autorização: VRAM em zero após o `off`.

## Riscos
| Risco | Resposta |
|---|---|
| Desligar durante o trabalho de um agente ou uso pessoal | Listar, confirmar; `--yes` nunca é padrão |
| Projetos pessoais e de trabalho na mesma distro | Aceito na decisão 0008; a separação continua sendo por pasta |
| A distro parar sozinha | Provas P2 e P2b definem como mantê-la ligada |
| A consulta de estado impedir a VM de dormir | Com a distro parada, só consultas pelo hospedeiro; ligada, o `status` precisa entrar nela. Prova P1 |
| Texto do `wsl.exe` muda com idioma e codificação | Usar só `--quiet` e nomes de distro; testar em português e inglês |

## Decisões já tomadas
- A `Ubuntu` atual é a distro dedicada, sem migração: [0008](../decisoes/0008-ubuntu-atual-como-dedicada.md).
- O legado só será arquivado no GitHub depois desta fase pronta e do Workmode publicado:
  [0009](../decisoes/0009-adiar-arquivamento-do-legado.md).

## Fora desta fase
Criar, migrar ou renomear distros, bandeja, histórico de telemetria, instalador, Linux nativo, `wslc` e compactação de disco.
