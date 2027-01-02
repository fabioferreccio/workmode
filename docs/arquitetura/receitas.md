# Receitas: quero mudar…

Por onde começar, na ordem em que se mexe. Antes de tudo: [padrões](padroes.md) e [glossário](glossario.md). No fim, sempre `tests/run.sh`.

## Uma ação nova no ambiente
Exemplo: reiniciar um contêiner.

1. **Regra:** um caso em `Action`, com o texto dele, em `core/src/environment/plan.rs`. Se vale para um item só, a escolha e a conferência ficam em
   `core/src/environment/single.rs`.
2. **Sistema:** o que ela executa, em `platform/src/windows.rs` e em `platform/src/linux.rs`. Se o comando for igual, em `platform/src/common.rs`.
3. **CLI:** o nome em `cli/src/args.rs`, a resposta em `cli/src/app.rs` e as amostras em `cli/amostras/`.
4. **Janela:** o pedido em `app/src/details.rs` e o botão em `app/janela/detalhes.js`. Se fecha algo, a página pergunta com `Confirm`.
5. **Documentação:** `docs/referencia/cli.md`, `docs/guias/usar-a-bandeja.md` e `CHANGELOG.md`.

Testes: no fim de cada arquivo do `core/`, `platform/src/windows_tests.rs`, `platform/src/linux_tests.rs`, `cli/src/app_tests.rs`, `app/src/details_tests.rs` e
`tests/tela/roteiro.js`.

## Um item novo na preparação
Exemplo: instalar outra ferramenta no Ubuntu.

Se é um pacote do Ubuntu de que outros itens precisam, sem versão nem configuração, basta o nome em `components/linux/steps/packages.sh`. Nos outros casos:

1. **O item:** um arquivo em `components/linux/steps/`, ou em `components/windows/machine/` ou `components/windows/user/`. Copie um parecido, como
   `components/linux/steps/gh.sh`.
2. **A lista:** em `components/linux/setup.sh` ou em `setup.ps1`, depois do que ele precisa.
3. **A versão:** em `schema/profile.schema.json` e nos dois exemplos de `config/`. Só se ele tiver versão. Campo obrigatório quebra os perfis que já
   existem: veja a [matriz](../../CONTRIBUTING.md).
4. **Documentação:** `docs/referencia/perfil-e-componentes.md` e `CHANGELOG.md`.

Testes: `tests/componentes.py` confere a lista; `tests/bash/setup.bats` e `tests/powershell/Setup.Tests.ps1`, o comportamento; `tests/container/run.sh`, a
instalação de verdade no Linux.

## Uma tela ou um dado novo em uma janela
Exemplo: mostrar mais um número em Detalhes.

1. **O valor:** vem do `core/`, já calculado. Se ainda não é lido, a porta fica em `core/src/ports.rs`, e quem a cumpre, em `platform/src/windows.rs` e
   `platform/src/linux.rs`. Um comando igual nos dois fica em `platform/src/common.rs`, como a leitura dos projetos.
2. **O tipo:** um campo ou um caso de `Screen` em `app/src/screens.rs`.
3. **Quem preenche:** o arquivo da janela em `app/src/`, como `app/src/details.rs`.
4. **O exemplo:** em `app/src/screens_tests.rs`. Depois, grave as cenas com `WORKMODE_GRAVAR_AMOSTRAS=1`, e a diferença aparece em `tests/tela/cenas.json`.
5. **O desenho:** o arquivo da janela em `app/janela/`, com as peças de `app/janela/componentes.js`.
6. **CLI:** se ela mostra o mesmo, `cli/src/app.rs` e as amostras em `cli/amostras/`.
7. **Documentação:** `docs/guias/usar-a-bandeja.md`, `docs/referencia/cli.md` e `CHANGELOG.md`. Se uma decisão limita o que a janela mostra, proponha
   a mudança nela antes.

Uma **janela** nova pede também o tamanho e o argumento em `app/src/shell.rs`, o clique em `app/src/desk.rs`, a entrada em `app/janela/inicio.js`, a pasta que a
desinstalação apaga em `app/instalador/ganchos.nsh` e uma linha em `tests/janelas-no-windows.ps1`.

Testes: o da janela, como `app/src/details_tests.rs`, e `tests/tela/roteiro.js`, com o que a pessoa faz.

## Um campo novo no perfil
Exemplo: o prazo para parar um contêiner, `stopTimeoutSeconds`.

1. **O formato:** `schema/profile.schema.json`, opcional e com limites. Ele vale para os três validadores.
2. **Certos e errados:** casos em `tests/perfil-casos.json`. Uma palavra do JSON Schema que ainda não era usada precisa entrar em `core/src/profile.rs`, em
   `components/linux/lib/profile.py` e em `components/windows/lib/profile.ps1`.
3. **Quem usa:** na regra, o campo e o valor padrão em `core/src/profile.rs`; no setup do Linux, `get secao.campo`; no do Windows, `$script:P`. O `platform/` não lê o perfil por conta própria:
   o valor chega dentro da `Action`, como o prazo de `StopContainer`.
4. **Perfil novo:** se a pessoa deve responder, a pergunta fica em `core/src/preparation/draft.rs`.
5. **Documentação:** `docs/referencia/perfil-e-componentes.md` e `CHANGELOG.md`.

Testes: os casos do passo 2 rodam nos três validadores; o uso, no arquivo da regra e em `core/src/profile.rs`.

## Só um texto
- Igual na CLI e na bandeja: `core/src/text.rs`.
- Só da janela: o arquivo dela em `app/janela/`.
- Do menu: `app/src/shell.rs`.

As amostras e as cenas mudam junto. Confira a diferença no commit.
