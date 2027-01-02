# Glossário

Um termo por ideia, igual na conversa, na tela e no código. O texto para a pessoa fica em português; o código, em inglês.

| Termo | No código | Significado |
|---|---|---|
| **Ambiente** | `environment` | O que o Workmode liga e desliga: distro ou Docker, contêineres, serviços e modelos |
| Ligado, pausado, desligado | `State` | Situação do ambiente, calculada do que foi lido |
| Retrato | `Snapshot` | Tudo o que foi lido do ambiente em uma consulta |
| Plano | `Plan`, `Action` | O que uma ação fará, na ordem. A simulação e a execução usam o mesmo |
| Ciclo | `Prepared` | Consultar, planejar, confirmar, conferir se nada mudou e executar |
| Sessão | `Session` | Terminal, editor ou agente aberto na distro, que o `off` encerraria |
| Distro | `Distro` | A distribuição do WSL indicada no perfil. Não existe no Linux nativo |
| Perfil | `Profile` | Arquivo com o que preparar e ligar neste computador |
| **Memória** | `memory` | Medir, mostrar quem ocupa mais e liberar sem fechar nada |
| Liberar memória | `reclaim` | Descarregar modelos, soltar o cache e encolher programas. Não é encerrar |
| Encerrar | `end` | Fechar todos os processos de um programa, a pedido |
| Maior consumo | `Ranking` | Nomes e memória, nunca argumentos ou caminhos |
| **Preparação** | `preparation` | Criar o perfil e instalar o que falta |
| Componente (setup) | `component` | Um item da preparação, com `check` e `apply` |
| **Automação** | `automation` | Pausar ou desligar sozinho, por falta de uso ou horário |
| Regra da automação | `Automation` | O que a pessoa escolheu |
| **Manutenção** | `maintenance` | Compactar o disco virtual da distro |
| **Projetos** | `projects` | Repositórios Git em `~/projetos`, só para ver e abrir |
| Commit solto | `Head::Commit` | O projeto está em um commit, fora de qualquer branch |
| Ilegível | `Unreadable` | O Git não respondeu por aquele projeto. Aparece na lista, com o motivo |
| Área | `area` | Pasta logo abaixo de `~/projetos`, como `pessoal`. Separa contextos que não se misturam |
| **Atualizações** | `updates` | Saber se há versão mais nova, a pedido. Não baixa nem instala |
| Pré-lançamento | `prerelease` | Versão publicada que ainda espera as provas em uso real |
| Porta | `trait` no `core` | O que uma regra precisa do sistema, sem dizer como |
| Adaptador | `platform`, `cli`, `app` | Quem cumpre uma porta ou traz o pedido da pessoa |
| Componente (tela) | `app/janela/` | Peça de página que se repete, como cartão e abas |
| Tela | `kind` | O que uma janela mostra em um momento, enviado pelo Rust |

"Liberar", "encerrar", "pausar" e "desligar" são ações diferentes e não se trocam, nem no texto nem no código.
