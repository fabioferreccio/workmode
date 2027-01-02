# `app/`: a bandeja e as janelas

Mostra o que o `core/` decidiu e leva o pedido da pessoa até ele. Vale também o [AGENTS.md da raiz](../AGENTS.md).

| Caminho | O que tem |
|---|---|
| `src/shell.rs` | A ligação com o Tauri: ícone, menu, janelas e diálogos. Nenhuma decisão |
| `src/desk.rs` | O que o menu mostra e o que cada clique faz. Testado sem o Tauri |
| `src/wizard.rs`, `src/details.rs`, `src/preferences.rs`, `src/projects.rs` | Uma janela cada: Preparar, Detalhes, Configurações e Projetos |
| `src/screens.rs` | Os tipos de tudo o que uma página recebe |
| `src/operation.rs`, `src/profiles.rs`, `src/pane.rs` | Ação pedida no menu ou em uma janela, lista de perfis e a conversa com a página |
| `janela/` | As páginas. `inicio.js` é a entrada, `componentes.js` traz as peças, e há um arquivo por janela: `preparar.js`, `detalhes.js`, `configuracoes.js` e `projetos.js` |
| `instalador/` | O que vai no instalador do Windows e o atalho do `.deb` |

- A página só desenha. Ela recebe a tela pronta em `mostrar` e devolve um pedido com `enviar`.
- Cada janela é outro processo, que termina ao fechar. Nada fica na memória.
- O que a página devolve é conferido de novo no Rust antes de agir.
- Texto do computador entra com `textContent`. Nenhum HTML montado, nenhuma biblioteca e nenhuma etapa de build.
- Mudou `janela/` ou `src/screens.rs`? Rode `../tests/tela/rodar.sh`. As cenas saem de `src/screens_tests.rs`.
- Como funciona: [bandeja](../docs/arquitetura/bandeja.md). Por quê: [decisão 0027](../docs/decisoes/0027-janelas-em-modulos-e-componentes.md).
