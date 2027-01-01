# Fase 3: bandeja no Windows

**Objetivo:** ligar, pausar, desligar e ver o consumo pelo ícone ao lado do relógio, com as mesmas regras da CLI.
**Situação:** em implementação, só com plataforma simulada. Desenho: [arquitetura da bandeja](../arquitetura/bandeja.md).

**Sequência**, pela [decisão 0014](../decisoes/0014-validacao-real-em-bloco.md): parte das tarefas 4 a 8 da
[Fase 2](fase-2-ciclo-na-cli.md), que **ainda não foram provadas em um Windows real**. As provas das Fases 0, 2 e 3 serão feitas
em bloco, e nenhuma versão final sai da `main` antes disso. A `0.2.0` sai como [pré-lançamento](../decisoes/0017-pre-lancamento-antes-das-provas.md).

## Escopo

| Entra | Fica fora |
|---|---|
| Ícone, menu e dica com estado e memória | Painel, gráficos, histórico e SQLite |
| Ligar, pausar e desligar com confirmação | Pausa por ociosidade; ligar o ambiente sozinho no login |
| Ver detalhes: contêineres, sessões e modelos | Ligar ou desligar um serviço isolado; consumo por contêiner; CPU, GPU e disco |
| Escolher o perfil | Editar o perfil |
| Abrir a bandeja com o Windows, desligado por padrão | Instalador, atualização automática e assinatura (Fase 4) |
| Windows 11 | Linux (Fase 5) e macOS (Fase 6) |

Também fora: atalho de teclado, tradução, telemetria e qualquer ação que a CLI não tenha.

## Tarefas
Em ordem, um commit ou mais por tarefa, com testes e documentação, na branch `feat/bandeja`. Nada é integrado na `main` durante a
implementação.

✔ concluída · ◐ implementada e testada com simulação, sem a prova real.

| # | Tipo | Entrega | Pronto quando |
|---|---|---|---|
| 1 ✔ | `refactor` | Mover o acesso ao Windows para `platform/` e o ciclo e os textos para `core/`. A CLI passa a usá-los | Os testes da CLI passam sem mudar o que esperam; `cli/` não tem mais `wsl.exe`, nem a ordem das etapas; saída, JSON e códigos iguais |
| 2 ◐ | `feat` | Uma operação por vez entre programas e nenhum console piscando | Com a trava presa, `on`, `pause` e `off` saem com `1` sem alterar nada e `status` funciona; matar o dono solta a trava; todo programa é aberto com `CREATE_NO_WINDOW` |
| 3 ◐ | `refactor` | Consulta leve e a regra que escolhe entre leve e completa | Teste com WSL falso: em 24 h simuladas, com a distro ligada só por um terminal, nenhuma consulta automática entra nela |
| 4 ◐ | `feat` | `app/` com ícone, estado, memória, "Ver detalhes…", escolha de perfil, instância única e Sair. Não altera o ambiente | `tests/run.sh` compila e confere `app/` para Windows; abrir duas vezes deixa um ícone só; perfil ausente ou inválido é explicado e pode ser trocado |
| 5 ◐ | `feat` | Ligar, pausar e desligar pelo menu | Todas as regras do `off` têm teste passando pela camada da bandeja; cancelar ou fechar o diálogo não altera nada; se algo mudou com o diálogo aberto, nada é feito |
| 6 ◐ | `feat` | Abrir com o Windows e aguentar suspensão, Explorer reiniciado e perfil apagado | Cada situação tem comportamento definido e teste, simulado ou no roteiro da VM; desmarcar remove a entrada do registro |
| 7 ◐ | `docs` | Guia do usuário, README e provas reais registradas | O guia explica como gerar e copiar o executável **com o `WebView2Loader.dll` na mesma pasta**, o primeiro uso e o aviso do SmartScreen; o README traz a situação da Fase 3 e ajusta "métricas em tempo real" ao que a [0011](../decisoes/0011-bandeja-sem-janela.md) definiu; todas as provas abaixo com resultado e metas de consumo medidas |

A tarefa 2 é `feat` porque recusar uma segunda operação ao mesmo tempo é comportamento novo para quem usa a CLI.
A tarefa 4 sobe o Rust mínimo do projeto de 1.88 para 1.92, exigido pelo Tauri.

**Sai da Fase 3 quando** as tarefas 1 a 7 estiverem prontas, as provas passarem e houver 2 semanas de uso real sem perda de
dados nem necessidade de recorrer ao `wsl --shutdown`.

## Testes

| Camada | O que cobre | Onde roda |
|---|---|---|
| `core/` | Plano, recusas, ciclo em dois passos, textos, escolha da consulta | Contêiner, em todo commit |
| `platform/` | Pedidos ao WSL, Docker e Ollama falsos; quedas em cada ponto; trava entre dois processos | Contêiner, em todo commit |
| CLI | Os testes atuais, como prova de que a tarefa 1 não mudou nada | Contêiner, em todo commit |
| Lógica da bandeja | Menu para cada estado, ocupado, falha, perfil inválido; cada item leva ao comando certo | Contêiner, em todo commit, sem Tauri |
| **CLI e bandeja iguais** | O mesmo ambiente falso nas duas portas: mesmo plano, mesmos avisos, mesmas ações, inclusive nas recusas | Contêiner, em todo commit |
| Ligação com o Tauri | Compila e passa pelo `clippy` para Windows. **Não prova que funciona** | Contêiner, em todo commit |
| Bandeja de verdade | Roteiro abaixo | VM Windows 11; máquina física só com autorização |

A compilação do Tauri pesa no `tests/run.sh`. Ela roda em paralelo com o resto, sem gerar release; se passar de 3 minutos, as
dependências vão para a imagem de teste.

### Provas na VM

| # | Prova | Passa se |
|---|---|---|
| B1 | Bandeja aberta 30 min com a VM parada | `vmmemWSL` não aparece |
| B2 | Distro ligada só por um terminal; fechar o terminal com a bandeja aberta | A distro para no mesmo tempo que pararia sem a bandeja |
| B3 | Ligar, fechar todos os terminais e sair da bandeja | Serviços de pé após 30 min |
| B4 | Desligar com terminal, editor e agente abertos | O diálogo lista tudo, `Cancelar` não altera nada e `Desligar` encerra só a distro do perfil |
| B5 | Abrir um editor na distro com o diálogo do `off` na tela e confirmar | Nada é feito e o motivo aparece |
| B6 | `workmode off` no terminal durante um "Ligar" da bandeja, e o contrário | O segundo é recusado |
| B7 | Encerrar a bandeja pelo Gerenciador de Tarefas em cada etapa | Nenhum dado perdido; reaberta, explica o estado e repetir conclui |
| B8 | Suspender e voltar; reiniciar o Explorer; sair e entrar na conta | O ícone volta e o estado fica certo em até 60 s |
| B9 | Repouso por 30 min, com tudo desligado | Até 100 MB de RAM e 1% de CPU, somando os programas que a bandeja abre |
| B10 | Usar o menu e os diálogos só pelo teclado, em português e inglês | Tudo é alcançável e Enter não desliga por acidente |

As metas da B9 vêm do [estudo](../arquitetura/estudo-dem-006.md) e são propostas: se não couberem, o número é revisto com a medida em
mãos.

## Riscos

| Risco | Resposta |
|---|---|
| A bandeja e a CLI divergirem nas proteções | Tarefa 1 antes de qualquer tela; teste que compara as duas portas |
| A tarefa 1 quebrar a CLI | Só mover código; testes sem mudar o esperado; a CLI é provada no bloco já com o código movido |
| A consulta periódica impedir a distro de parar | Consulta leve por padrão, regra no `core/`, provas B1 e B2 |
| Medir memória pelo PowerShell a cada minuto custar caro | Prova B9. Se passar da meta: aumentar o intervalo ou trocar a medição por uma biblioteca |
| Desligar por clique ou Enter acidental | Diálogo sempre, com a lista; prova B10. Se o botão inicial for `Desligar` e não der para trocar, a confirmação muda de forma |
| Lista longa não caber no diálogo do sistema | Agrupar por tipo e dizer quantos ficaram de fora, apontando para `workmode status`. Nunca cortar em silêncio |
| Alvo GNU pouco testado pelo Tauri | O executável é aberto na VM no bloco de provas da decisão 0014. Se falhar, compilar com MSVC no Windows |
| Muito mais dependências | Versões presas no `Cargo.lock`; só os plugins usados; Tauri só no alvo Windows |
| Fase 2 mudar depois das provas reais e obrigar a refazer parte da bandeja | Risco aceito na decisão 0014; as regras ficam no `core/` e no `platform/`, então a correção vale para as duas portas |
| Executável sem assinatura: aviso do SmartScreen | Aceito na [decisão 0005](../decisoes/0005-uso-interno.md); explicar no guia |

## Decisões já tomadas
- Implementar agora e provar em bloco: [0014](../decisoes/0014-validacao-real-em-bloco.md).
- Bandeja sem janela, painel nem histórico nesta fase: [0011](../decisoes/0011-bandeja-sem-janela.md).
