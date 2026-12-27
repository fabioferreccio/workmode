# Contribuir com o Workmode

## Fluxo
1. Crie uma branch a partir de `main`: `feat/…`, `fix/…`, `docs/…` ou `refactor/…`.
2. Mude uma coisa por vez, com o teste correspondente.
3. Rode `tests/run.sh`. Se mexeu em `components/linux`, rode também `tests/container/run.sh`.
4. Atualize a documentação no mesmo commit.

## Commits
- Formato: `tipo: resumo no infinitivo`, em português. Tipos: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`.
- Explique o motivo no corpo quando ele não for óbvio.
- Sem `Co-Authored-By`, assinatura, crédito ou menção a ferramentas de IA.
- Nunca inclua perfil real, credencial ou dado de cliente.

## Criar um componente
Todo componente tem duas partes: **conferir**, que nunca altera nada, e **aplicar**.

**Linux:** crie `components/linux/steps/<nome>.sh` com `check_<nome>` e `apply_<nome>`, trocando `-` por `_`, e inclua o
nome em `COMPONENTS`, no `components/linux/setup.sh`. O `check` termina com `ok`, `missing` ou `diverge`; o `apply` só
altera o sistema por meio de `change`.

**Windows:** crie o arquivo em `components/windows/machine` (exige administrador) ou `user`, com `Register-Component`, e
inclua o nome na lista do `setup.ps1`. Toda alteração fica dentro de `Invoke-Change`.

Nos dois casos:
- rodar duas vezes não pode gerar mudança na segunda;
- configuração existente e diferente é `divergente` e só muda com autorização e backup;
- atualize [perfil e componentes](docs/referencia/perfil-e-componentes.md); o teste de documentação cobra isso.

## Código
- PowerShell compatível com a versão 5.1, em UTF-8 com BOM e CRLF. O `.gitattributes` cuida do CRLF, não do BOM.
- Bash aprovado pelo shellcheck. Python só com a biblioteca padrão.
- Simplicidade primeiro: sem dependência ou camada nova sem uso imediato.

## Documentação
- Um assunto, um lugar; nos outros, um link.
- Guias em `docs/guias`, consulta em `docs/referencia`, arquitetura em `docs/arquitetura`,
  decisões em `docs/decisoes`, planos em `docs/planos`.
- Diga o que não foi testado e não descreva como pronto o que é plano.
- Escreva `Workmode` no texto e `workmode` em comando, pasta e pacote.
- `CLAUDE.md` só importa o `AGENTS.md`. Não é link simbólico porque, no Windows, o Git pode não criá-lo.
