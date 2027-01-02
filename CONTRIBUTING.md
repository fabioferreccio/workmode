# Contribuir com o Workmode

## Fluxo
Seguimos o GitHub Flow: a `main` está sempre pronta para uso e toda mudança passa por uma branch curta.

1. Crie a branch a partir da `main` atual: `feat/…`, `fix/…`, `docs/…` ou outro tipo da matriz.
2. Mude uma coisa por vez, com teste e documentação no mesmo commit.
3. Se o usuário percebe a mudança, anote em `[Unreleased]` no [CHANGELOG](CHANGELOG.md).
4. Rode `tests/run.sh`. Se mexeu em `components/linux`, rode também `tests/container/run.sh`.
5. Abra o PR com o [modelo](.github/pull_request_template.md). Enquanto não houver repositório remoto, use-o como lista de
   conferência.
6. Integre sem commit de merge, com 0 falhas, e apague a branch.

Integração e lançamento, comando a comando: [versionamento](docs/guias/versionamento.md).

## Commits
Formato [Conventional Commits](https://www.conventionalcommits.org/pt-br/v1.0.0/), em português:

```
tipo: resumo no infinitivo

Motivo, quando não for óbvio.

BREAKING CHANGE: o que quebra e como adaptar
```

- Sem `Co-Authored-By`, assinatura, crédito ou menção a ferramentas de IA. Vale para commit, tag e PR.
- Nunca inclua perfil real, credencial ou dado de cliente.

## Matriz de versão
Se mudar aqui, mude igual no `AGENTS.md`; um teste compara os dois.

<!-- matriz:inicio -->
**1. Classifique cada mudança. Pare na primeira resposta "sim".**

| # | Pergunta | Tipo |
|---|---|---|
| 1 | Só muda documentação? | `docs` |
| 2 | Só muda testes? | `test` |
| 3 | Só muda empacotamento ou dependência de build? | `build` |
| 4 | Só muda a integração contínua? | `ci` |
| 5 | Corrige um comportamento diferente do documentado ou pretendido? | `fix` |
| 6 | O usuário passa a poder fazer algo novo ou vê um comportamento novo? | `feat` |
| 7 | O resultado é o mesmo, só que mais rápido ou com menos recurso? | `perf` |
| 8 | O código muda e o comportamento não? | `refactor` |
| 9 | Nenhuma das anteriores | `chore` |

**2. Verifique se quebra compatibilidade, seja qual for o tipo.** Quebra se quem usa a versão anterior precisa mudar algo
para continuar funcionando. Conta como interface pública:
- parâmetros, nomes de componentes e códigos de saída de `setup.ps1` e `setup.sh`, e da CLI quando existir;
- formato do perfil: remover ou renomear campo, tornar campo obrigatório ou recusar valor antes aceito;
- saída `--json`, quando existir;
- marcadores do `~/.bashrc` e pastas de log e backup.

Se quebra: `!` depois do tipo **e** rodapé `BREAKING CHANGE: o que quebra e como adaptar`.

**3. Calcule a próxima versão** pela maior linha que aparecer nos commits desde a última tag:

| Maior mudança | Versão atual `0.x` | Versão atual `1.0.0` ou maior |
|---|---|---|
| `BREAKING CHANGE` | MINOR: `0.4.2` → `0.5.0` | MAJOR: `1.4.2` → `2.0.0` |
| `feat` | MINOR: `0.4.2` → `0.5.0` | MINOR: `1.4.2` → `1.5.0` |
| `fix` ou `perf` | PATCH: `0.4.2` → `0.4.3` | PATCH: `1.4.2` → `1.4.3` |
| Só os demais tipos | Não lança versão | Não lança versão |

- Um único incremento por lançamento, mesmo com vários commits. Ao subir um número, zere os da direita.
- Passar de `0.x` para `1.0.0` nunca é automático: é decisão do responsável pelo projeto.
- Na dúvida entre dois tipos, separe em dois commits. Se não der, use o de maior incremento.
<!-- matriz:fim -->

## Escrever código
Por onde começar, para cada tipo de mudança: [receitas](docs/arquitetura/receitas.md). Onde cada coisa mora, com um exemplo certo e um errado:
[padrões de código](docs/arquitetura/padroes.md). Os nomes vêm do
[glossário](docs/arquitetura/glossario.md).

## Criar um componente
Todo componente tem duas partes: **conferir**, que nunca altera nada, e **aplicar**.

**Linux:** crie `components/linux/steps/<nome>.sh` com `check_<nome>` e `apply_<nome>`, trocando `-` por `_`, e inclua o
nome em `COMPONENTS`, no `components/linux/setup.sh`. O `check` termina com `ok`, `missing` ou `diverge`; o `apply` só
altera o sistema por meio de `change`.

**Windows:** crie o arquivo em `components/windows/machine` (exige administrador) ou `user`, com `Register-Component`, e
inclua o nome na lista do `setup.ps1`. Toda alteração fica dentro de `Invoke-Change`.

Nos dois casos:
- comece com a linha que diz o que ele faz, do que depende e se exige administrador ([exemplo](docs/arquitetura/padroes.md#scripts));
- rodar duas vezes não pode gerar mudança na segunda;
- configuração existente e diferente é `divergente` e só muda com autorização e backup;
- atualize [perfil e componentes](docs/referencia/perfil-e-componentes.md); o `tests/componentes.py` cobra isso.

## Código
- PowerShell compatível com a versão 5.1, em UTF-8 com BOM e CRLF. O `.gitattributes` cuida do CRLF, não do BOM.
- Rust formatado com `cargo fmt` e sem aviso do `clippy`. O sistema só é alterado
  pelos pontos listados em "Nunca", no [AGENTS.md](AGENTS.md#nunca).
- Regra nova no perfil: mude o esquema e inclua casos em `tests/perfil-casos.json`, que valem para os três validadores. Se usar uma palavra de JSON
  Schema ainda não suportada, implemente-a nos três.
- Bash aprovado pelo shellcheck. Python só com a biblioteca padrão.
- Simplicidade primeiro: sem dependência ou camada nova sem uso imediato.

## Documentação
- Um assunto, um lugar; nos outros, um link.
- Guias em `docs/guias`, consulta em `docs/referencia`, arquitetura em `docs/arquitetura`,
  decisões em `docs/decisoes`, planos em `docs/planos`.
- Diga o que não foi testado e não descreva como pronto o que é plano.
- Escreva `Workmode` no texto e `workmode` em comando, pasta e pacote.
- `CLAUDE.md` só importa o `AGENTS.md`. Não é link simbólico porque, no Windows, o Git pode não criá-lo.
