# `core/`: as regras

Regra pura: recebe o que foi lido, decide e devolve um plano ou um texto. Nenhum arquivo, comando, relógio ou rede.
Vale também o [AGENTS.md da raiz](../AGENTS.md).

| Caminho | O que tem |
|---|---|
| `src/environment/` | Estado (`state.rs`), planos (`plan.rs`), ciclo de uma ação (`cycle.rs`), sessões e contêineres (`inventory.rs`), ação em um item só (`single.rs`), servidor do Ollama (`ollama.rs`) e de quanto em quanto tempo consultar (`watch.rs`) |
| `src/memory/` | Quem ocupa mais (`ranking.rs`), liberar (`reclaim.rs`), encerrar (`programs.rs`) e memória de vídeo (`gpu.rs`) |
| `src/preparation/` | Perfil novo (`draft.rs`) e instalação (`setup.rs`) |
| `src/automation/` | Pausar ou desligar sozinho (`routine.rs`) |
| `src/maintenance/` | Disco virtual (`disk.rs`) |
| `src/projects/` | Repositórios de `~/projetos`: ordem e busca (`mod.rs`), leitura do Git (`git.rs`) e pasta segura (`folder.rs`) |
| `src/updates/` | Versão instalada, comparação e leitura da lista de versões (`mod.rs`) |
| `src/ports.rs` | O que as regras pedem ao sistema, uma porta por assunto |
| `src/profile.rs`, `src/text.rs` | O perfil e os textos que a CLI e a bandeja mostram igual |

- Precisa de algo do sistema? Peça por uma porta. Quem a cumpre é o `platform/`.
- Arquivo novo entra na pasta do assunto dele. Não há `util` nem `helpers`.
- O teste fica no fim do próprio arquivo, com um sistema falso.
- `../tests/arquitetura.py` recusa o que foge disso. Por quê: [decisão 0026](../docs/decisoes/0026-contextos-e-portas-no-nucleo.md).
