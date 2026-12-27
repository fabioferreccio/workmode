# Fase 2: ligar e desligar pela CLI

**Objetivo:** comando `back-dev` no Windows que liga, pausa, desliga e mostra o estado do ambiente.
**Depende de:** [Fase 0](fase-0-checklist.md) aprovada para as tarefas 4 a 8. As tarefas 1 a 3 podem começar antes.

## Comandos

| Comando | O que faz |
|---|---|
| `back-dev status` | Estado, consumo e o que está ligado. Nunca acorda a VM |
| `back-dev on` | Liga a distro, espera o Docker e sobe os serviços do perfil |
| `back-dev pause` | Para os contêineres e descarrega modelos do Ollama |
| `back-dev off` | Pausa, encerra a distro e informa quanto voltou |

Opções: `--profile`, `--json`, `--dry-run` e `--yes`.
Saída: `0` certo, `1` erro, `2` há pendência ou falta confirmação, como no setup atual.

## Regras do `off`
1. Mostrar o que será encerrado: contêineres, sessões abertas e agentes em execução.
2. Pedir confirmação. Sem terminal e sem `--yes`, sair com `2` sem alterar nada.
3. Parar só os contêineres da distro dedicada, com prazo. Se algum não parar, interromper e avisar.
4. Encerrar **apenas** a distro dedicada, com `wsl --terminate`.
5. Deixar a VM parar sozinha por ociosidade. **Não usar `wsl --shutdown`**, que derrubaria outra distro aberta nesse
   intervalo. Se a prova P4 mostrar que a VM não para, rever este ponto em uma nova decisão.
6. Se outra distro estiver ligada, dizer qual e que a RAM não voltará por completo.
7. Nunca apagar volume, imagem, contêiner ou distro.

## Desenho

```
cli/   argumentos, texto e JSON
core/  estado e planos (puro, sem tocar no sistema)
       trait Platform: consultar, ligar, pausar, desligar, medir
       └─ windows: chama wsl.exe, a API do Ollama e contadores do Windows
```

`on`, `pause` e `off` primeiro montam um **plano**, uma lista de ações. `--dry-run` mostra o plano; a execução percorre a
mesma lista. É o equivalente ao `Invoke-Change` de hoje e permite testar sem Windows.

Acréscimos ao perfil, todos opcionais para não invalidar os atuais:

```json
"lifecycle": {
  "distro": "back-dev",
  "composeFiles": ["/home/usuario/projetos/infra/compose.yaml"],
  "stopTimeoutSeconds": 30
}
```

## Tarefas

| # | Entrega | Pronto quando |
|---|---|---|
| 1 | `core/` e `cli/` em Rust, com formatação, lint e testes em contêiner no `tests/run.sh` | `back-dev --version` compila para Windows e os testes passam |
| 2 | Estado, planos e regras do `off` com plataforma falsa | Todas as regras acima têm teste, inclusive as recusas |
| 3 | `lifecycle` no esquema, nos validadores Bash e PowerShell e nos exemplos | Perfis antigos continuam válidos; inválidos são recusados nos dois lados |
| 4 | Componente que cria a distro dedicada com `wsl --install Ubuntu --name …` | `Ubuntu` existente intocada; segunda execução sem mudança |
| 5 | `status` real no Windows | Com a VM parada, 20 consultas seguidas não a ligam |
| 6 | `on` com sessão que mantém a distro ligada | Serviços de pé 30 min sem terminal aberto |
| 7 | `pause` e `off` reais | Metas da decisão 0006; Postgres íntegro após 10 ciclos |
| 8 | Falhas forçadas e guia do usuário | Queda no meio de cada etapa não perde dados e `status` explica o estado |

Cada tarefa é uma branch com testes e documentação.

## Testes
- **Contêiner, em todo commit:** planos, regras, JSON e perfis.
- **VM Windows, antes de concluir a fase:** tarefas 4 a 8. O `wsl.exe` real não roda nos contêineres.
- **Máquina física com NVIDIA, com autorização:** VRAM em zero após `off`.

## Riscos
| Risco | Resposta |
|---|---|
| Desligar durante o trabalho de um agente | Listar, confirmar; `--yes` nunca é padrão |
| A distro parar sozinha | Provas P2 e P2b definem como mantê-la ligada |
| A consulta de estado impedir a VM de dormir | Só consultas pelo hospedeiro; prova P1 |
| `wsl --install --name` exigir WSL mais novo que o mínimo do perfil (2.4.0) | Conferir na Fase 0 e subir o mínimo se preciso |
| Texto do `wsl.exe` muda com idioma e codificação | Usar só `--quiet` e nomes de distro; testar em português e inglês |

## Decisão em aberto
**O que fazer com a distro `Ubuntu` atual**, onde estão hoje projetos e agentes? Enquanto ela estiver ligada, a VM não para e
a meta de RAM não é atingida.

- **Recomendada:** criar a dedicada vazia e migrar projeto a projeto, mantendo a `Ubuntu` até o fim. Mais lenta e reversível.
- **Alternativa 1:** adotar a própria `Ubuntu` como dedicada. Sem migração, mas mistura uso pessoal e trabalho.
- **Alternativa 2:** exportar a `Ubuntu` e importar como `back-dev`. Leva tudo de uma vez, inclusive resíduos, e ocupa o
  dobro do disco até a conferência.

Bloqueia a tarefa 4 em diante.

## Fora desta fase
Bandeja, histórico de telemetria, instalador, Linux nativo, `wslc` e compactação de disco.
