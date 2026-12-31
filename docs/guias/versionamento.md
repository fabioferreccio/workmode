# Versionamento

As regras para escolher o tipo e a versão estão na matriz do [CONTRIBUTING](../../CONTRIBUTING.md). Aqui está o passo a
passo. O motivo está na [decisão 0010](../decisoes/0010-fluxo-git-e-versionamento.md).

## Fazer uma mudança

```bash
git switch main
git switch -c feat/listar-sessoes
# editar, testar e anotar em [Unreleased]
tests/run.sh
git add <arquivos>
git commit -m "feat: listar sessões abertas antes de desligar"
```

## Integrar

```bash
git rebase main                  # só se a main andou; rode os testes de novo
git switch main
git merge --ff-only feat/listar-sessoes
git branch -d feat/listar-sessoes
```

Com repositório remoto, o PR substitui o `merge`: use "Rebase and merge".

Todo PR passa sozinho por cinco conferências: **Testes**, **Rust no Windows**, **Ciclo no Linux**, **Dependências** e **Privacidade**.
Se mudar o que entra no `.deb`, passa também pela **Pacote Linux**, que o gera, instala e remove. A de
privacidade olha também o merge de teste que o GitHub cria: se ela falhar em "committer" ou "autor", o e-mail da conta está exposto.
Ligue **Settings → Emails → Keep my email addresses private**, feche e reabra o PR.

Para conferir antes do push, com um arquivo **fora do repositório** listando os nomes e e-mails que não podem aparecer:

```bash
python3 tests/privacidade.py HEAD --termos ~/termos-particulares.txt
```

### Tornar as conferências obrigatórias
Uma vez, por quem administra o repositório, depois que elas rodarem pela primeira vez: **Settings → Branches → main → Require
status checks to pass**, e marque as cinco. **Não marque** a **Pacote Linux**: ela não roda em todo PR, e a regra ficaria esperando por ela.

## Lançar uma versão

1. Veja o que entrou desde a última tag:
   ```bash
   git log "$(git describe --tags --abbrev=0)..main" --format='%s%n%b'
   ```
2. Escolha o número pela matriz. Se só houver tipos que não lançam versão, pare aqui.
3. Crie a branch `chore/lancar-X.Y.Z`.
4. No `CHANGELOG.md`, mova o conteúdo de `[Unreleased]` para `## [X.Y.Z] - AAAA-MM-DD` e deixe `[Unreleased]` vazio no topo.
5. Atualize o `VERSION` com o mesmo número.
6. Rode `tests/run.sh`, faça o commit `chore: lançar versão X.Y.Z` e envie a branch. **O envio já é o ensaio:** o workflow
   **Lançamento** gera todos os arquivos sem publicar. Baixe o `lancamento` da página da execução e teste. Só integre se passar.
7. Na `main` atualizada, crie a tag e confira:
   ```bash
   git switch main && git pull --ff-only
   git tag -a "v$(cat VERSION)" -m "Workmode $(cat VERSION)"
   git describe --exact-match
   ```

8. Envie só a tag, com `git push origin "v$(cat VERSION)"`. O workflow refaz tudo, atesta a origem e cria o Release **em
   rascunho**.
9. Outra pessoa, de preferência, baixa os arquivos do rascunho, segue o guia [baixar e conferir](baixar-e-conferir.md), usa o
   programa e clica em **Publish release**.

Enviar branch ou tag e publicar são passos com autorização própria. Tag criada não se move: se a versão saiu errada, lance outra.

| Se | Faça |
|---|---|
| O ensaio falhar | Corrija na branch e envie de novo; nada foi publicado |
| A tag falhar por instabilidade do GitHub | Repita a execução: o rascunho é refeito, sem duplicar |
| A tag falhar por erro no projeto | Corrija e lance o próximo PATCH |
| O erro aparecer depois de publicar | Lance o próximo PATCH. O publicado não muda |

### Travar o que foi publicado
Uma vez, por quem administra o repositório, antes do primeiro Release com arquivos: **Settings → General → Releases → Enable release
immutability**.

## Exemplos

| Commits desde a última tag | Atual | Próxima |
|---|---|---|
| `docs`, `refactor` | `0.1.0` | nenhuma |
| `fix`, `fix`, `docs` | `0.1.0` | `0.1.1` |
| `feat`, `fix` | `0.1.1` | `0.2.0` |
| `feat!` com `BREAKING CHANGE` | `0.2.0` | `0.3.0` |
| `fix!` com `BREAKING CHANGE` | `1.4.2` | `2.0.0` |

## Grupos do CHANGELOG
`Adicionado`, `Alterado`, `Obsoleto`, `Removido`, `Corrigido` e `Segurança`. Escreva para quem usa, não para quem programou.
Quebra de compatibilidade começa com **Quebra:** e diz como adaptar.
